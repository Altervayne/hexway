//! A complete INI reader and the typed mapping from an INI document to
//! `AppConfig`, hand-rolled in std. The reader is whole, not a subset: it strips
//! whole-line `#`/`;` comments, tracks `[section]` headers, splits `key = value`
//! on the first `=`, trims surrounding whitespace, and absorbs a leading
//! byte-order mark and CRLF line endings. Section headers carry raw monitor
//! device names with backslashes (`[\\.\DISPLAY1]`) and are never unescaped. The
//! mapping is fail-soft: a missing key falls back to that field's default and a
//! present-but-broken value is clamped or defaulted, never rejected — only a
//! structurally malformed document (an unterminated header, a line that is
//! neither comment, header, nor assignment) is an `Error`, which the loader turns
//! into defaults so a bad file still runs.

// -- Std Imports --
use std::error::Error as StandardError;
use std::fmt::{self, Display, Formatter};
use std::time::Duration;

// -- Crate Imports --
use super::app_config::{AppConfig, BarConfig, LauncherConfig, MonitoringConfig};
use super::docking::{DockEdge, DockingConfiguration, MonitorDockingPreference};

// ##############
// # Ini reader #
// ##############

/// A parsed INI file: its sections in file order, each holding its entries in
/// file order. Entries before the first header live in a leading nameless
/// section. Deliberately not public — the outside world consumes `AppConfig`, not
/// the raw document.
struct IniDocument {
    sections: Vec<IniSection>,
}

impl IniDocument {
    /// The section with a given name, if the file declared one.
    fn section(&self, name: &str) -> Option<&IniSection> {
        self.sections
            .iter()
            .find(|section| section.name == name)
    }

    /// Every section, in the order the file declared them.
    fn sections(&self) -> &[IniSection] {
        &self.sections
    }
}

/// One `[name]` section and the `key = value` entries under it. The name is the
/// text between the brackets verbatim, so a monitor device name keeps its
/// backslashes.
struct IniSection {
    name: String,
    entries: Vec<(String, String)>,
}

impl IniSection {
    fn new(name: String) -> IniSection {
        IniSection {
            name,
            entries: Vec::new(),
        }
    }

    /// The value for a key, if present. The last assignment wins — the
    /// conventional resolution when a file repeats a key.
    fn value(&self, key: &str) -> Option<&str> {
        self.entries
            .iter()
            .rev()
            .find(|(candidate, _)| candidate == key)
            .map(|(_, value)| value.as_str())
    }
}

/// Read an INI document from text. Fails only on a structurally malformed line;
/// broken *values* are the mapping's concern, not the reader's.
fn parse(contents: &str) -> Result<IniDocument, Error> {
    let mut sections: Vec<IniSection> = Vec::new();
    let mut current = IniSection::new(String::new());

    for (line_index, raw_line) in contents.lines().enumerate() {
        // A UTF-8 byte-order mark survives `read_to_string` as a leading U+FEFF on
        // the first line; strip it there so the first real line parses. `lines()`
        // already splits on `\n` and drops a trailing `\r`, so CRLF files need no
        // special handling here.
        let line = if line_index == 0 {
            strip_byte_order_mark(raw_line)
        } else {
            raw_line
        };
        let trimmed = line.trim();
        let line_number = line_index + 1;

        // A blank line or a whole-line comment carries nothing to record. Only a
        // leading `#`/`;` opens a comment: a value may legitimately contain those
        // characters (a path, a label), so an inline occurrence is never one.
        if trimmed.is_empty() || is_comment_line(trimmed) {
            continue;
        }

        // A section header. The text between the brackets is the section name,
        // taken verbatim — monitor device names are the headers and carry
        // backslashes (`\\.\DISPLAY1`), which nothing here unescapes.
        if let Some(after_open_bracket) = trimmed.strip_prefix('[') {
            let Some(name) = after_open_bracket.strip_suffix(']') else {
                return Err(Error::UnterminatedSectionHeader { line_number });
            };
            sections.push(current);
            current = IniSection::new(name.trim().to_owned());
            continue;
        }

        // Otherwise a `key = value` entry, split on the first `=` so the value may
        // itself contain one.
        let Some((key, value)) = trimmed.split_once('=') else {
            return Err(Error::EntryOutsideAssignment { line_number });
        };
        let key = key.trim();
        if key.is_empty() {
            return Err(Error::EntryWithEmptyKey { line_number });
        }
        current
            .entries
            .push((key.to_owned(), value.trim().to_owned()));
    }

    // Close the final (or only) section — the leading nameless one when the file
    // has no headers at all.
    sections.push(current);
    Ok(IniDocument { sections })
}

/// Strip a leading UTF-8 byte-order mark, if present.
fn strip_byte_order_mark(line: &str) -> &str {
    line.strip_prefix('\u{FEFF}').unwrap_or(line)
}

/// Whether a trimmed line is a whole-line comment.
fn is_comment_line(trimmed_line: &str) -> bool {
    trimmed_line.starts_with('#') || trimmed_line.starts_with(';')
}

// #######################
// # App config mapping #
// #######################

// The reserved section names. Every other header names a monitor by device name,
// so these three words are the only ones the mapping treats as scalar settings.
const SECTION_BAR: &str = "bar";
const SECTION_LAUNCHER: &str = "launcher";
const SECTION_MONITORING: &str = "monitoring";

// The keys within the reserved sections.
const KEY_THICKNESS: &str = "thickness_logical_pixels";
const KEY_LABEL: &str = "label";
const KEY_TARGET: &str = "target";
const KEY_SAMPLE_INTERVAL: &str = "sample_interval";

// The keys within a monitor's docking section.
const KEY_EDGE: &str = "edge";
const KEY_ENABLED: &str = "enabled";

/// Read text into an `AppConfig`. A structurally malformed file is an `Error`
/// (the loader turns it into defaults); otherwise every field is filled from the
/// file or, when absent or broken, from its default.
pub(super) fn parse_app_config(contents: &str) -> Result<AppConfig, Error> {
    let document = parse(contents)?;
    Ok(map_document(&document))
}

/// Map a parsed document into the typed config, field by field.
fn map_document(document: &IniDocument) -> AppConfig {
    let mut docking = DockingConfiguration::new();
    for section in document.sections() {
        // The leading nameless section and the three reserved scalar sections are
        // not monitors; every remaining header names a monitor by device name.
        if section.name.is_empty() || is_reserved_section(&section.name) {
            continue;
        }
        docking.set_preference(map_docking_preference(section));
    }

    AppConfig {
        bar: map_bar(document.section(SECTION_BAR)),
        docking,
        launcher: map_launcher(document.section(SECTION_LAUNCHER)),
        monitoring: map_monitoring(document.section(SECTION_MONITORING)),
    }
}

/// Whether a section name is one of the reserved scalar sections rather than a
/// monitor device name.
fn is_reserved_section(name: &str) -> bool {
    name == SECTION_BAR || name == SECTION_LAUNCHER || name == SECTION_MONITORING
}

/// Map the `[bar]` section, clamping the thickness into its sane range and
/// falling back to the default when it is absent or unparseable.
fn map_bar(section: Option<&IniSection>) -> BarConfig {
    let thickness = section
        .and_then(|section| section.value(KEY_THICKNESS))
        .and_then(parse_finite_thickness)
        .unwrap_or(BarConfig::DEFAULT_THICKNESS_LOGICAL_PIXELS)
        .clamp(
            BarConfig::MINIMUM_THICKNESS_LOGICAL_PIXELS,
            BarConfig::MAXIMUM_THICKNESS_LOGICAL_PIXELS,
        );
    BarConfig {
        thickness_logical_pixels: thickness,
    }
}

/// Map the `[launcher]` section, treating an absent or blank value as the
/// default — a launcher with no target could launch nothing and one with no label
/// would draw nothing.
fn map_launcher(section: Option<&IniSection>) -> LauncherConfig {
    LauncherConfig {
        label: non_empty_value(section, KEY_LABEL)
            .unwrap_or_else(|| LauncherConfig::DEFAULT_LABEL.to_owned()),
        target: non_empty_value(section, KEY_TARGET)
            .unwrap_or_else(|| LauncherConfig::DEFAULT_TARGET.to_owned()),
    }
}

/// Map the `[monitoring]` section, reading the interval as whole milliseconds and
/// clamping it away from a busy-spin floor, falling back to the default when it is
/// absent or unparseable.
fn map_monitoring(section: Option<&IniSection>) -> MonitoringConfig {
    let milliseconds = section
        .and_then(|section| section.value(KEY_SAMPLE_INTERVAL))
        .and_then(|raw_value| raw_value.trim().parse::<u64>().ok())
        .unwrap_or(MonitoringConfig::DEFAULT_SAMPLE_INTERVAL_MILLISECONDS)
        .clamp(
            MonitoringConfig::MINIMUM_SAMPLE_INTERVAL_MILLISECONDS,
            MonitoringConfig::MAXIMUM_SAMPLE_INTERVAL_MILLISECONDS,
        );
    MonitoringConfig {
        sample_interval: Duration::from_millis(milliseconds),
    }
}

/// Map a monitor's docking section into a preference: an unknown or missing edge
/// defaults to the bottom, and a monitor the user bothered to list is enabled
/// unless it says otherwise.
fn map_docking_preference(section: &IniSection) -> MonitorDockingPreference {
    let edge = section
        .value(KEY_EDGE)
        .and_then(parse_edge)
        .unwrap_or(DockEdge::DEFAULT);
    let enabled = section
        .value(KEY_ENABLED)
        .and_then(parse_bool)
        .unwrap_or(true);
    MonitorDockingPreference::new(section.name.clone(), edge, enabled)
}

/// A section's value for a key, but only when it is present and non-blank.
fn non_empty_value(section: Option<&IniSection>, key: &str) -> Option<String> {
    section
        .and_then(|section| section.value(key))
        .map(str::trim)
        .filter(|value| !value.is_empty())
        .map(str::to_owned)
}

/// Parse a thickness value, rejecting a non-finite number (e.g. `NaN`, `inf`) so
/// it degrades to the default rather than poisoning the later clamp.
fn parse_finite_thickness(raw_value: &str) -> Option<f32> {
    let parsed = raw_value.trim().parse::<f32>().ok()?;
    parsed.is_finite().then_some(parsed)
}

/// Parse a dock edge name, case-insensitively.
fn parse_edge(raw_value: &str) -> Option<DockEdge> {
    match raw_value.trim().to_ascii_lowercase().as_str() {
        "top" => Some(DockEdge::Top),
        "bottom" => Some(DockEdge::Bottom),
        "left" => Some(DockEdge::Left),
        "right" => Some(DockEdge::Right),
        _ => None,
    }
}

/// Parse a boolean, case-insensitively.
fn parse_bool(raw_value: &str) -> Option<bool> {
    match raw_value.trim().to_ascii_lowercase().as_str() {
        "true" => Some(true),
        "false" => Some(false),
        _ => None,
    }
}

// #########
// # Error #
// #########
//
// The reader's error enum, for structural faults only. It stays internal to
// `config`: it is deliberately NOT composed into `crate::Error`, so a future
// `load(path)?` cannot compile and a bad config can never abort startup — the
// loader must handle it into defaults by hand.

#[derive(Debug)]
pub(super) enum Error {
    UnterminatedSectionHeader { line_number: usize },
    EntryOutsideAssignment { line_number: usize },
    EntryWithEmptyKey { line_number: usize },
}

impl Display for Error {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        match self {
            Error::UnterminatedSectionHeader { line_number } => write!(
                formatter,
                "line {line_number}: section header is missing its closing ']'"
            ),
            Error::EntryOutsideAssignment { line_number } => write!(
                formatter,
                "line {line_number}: expected a 'key = value' entry, a section header, or a comment"
            ),
            Error::EntryWithEmptyKey { line_number } => {
                write!(formatter, "line {line_number}: assignment has no key before '='")
            }
        }
    }
}

impl StandardError for Error {}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::{
        AppConfig, BarConfig, DockEdge, DockingConfiguration, Error, LauncherConfig,
        MonitorDockingPreference, MonitoringConfig, parse, parse_app_config,
    };
    use std::time::Duration;

    // The raw device name a monitor section is keyed by, backslashes and all —
    // exactly the `[\\.\DISPLAY1]` form the platform reports.
    const DISPLAY_ONE_DEVICE_NAME: &str = "\\\\.\\DISPLAY1";
    const DISPLAY_TWO_DEVICE_NAME: &str = "\\\\.\\DISPLAY2";

    #[test]
    fn empty_file_yields_defaults() {
        assert_eq!(parse_app_config("").unwrap(), AppConfig::default());
    }

    #[test]
    fn sections_without_keys_yield_defaults() {
        let contents = "[bar]\n[launcher]\n[monitoring]\n";
        assert_eq!(parse_app_config(contents).unwrap(), AppConfig::default());
    }

    #[test]
    fn missing_thickness_key_falls_back_to_default() {
        let config = parse_app_config("[bar]\n").unwrap();
        assert_eq!(
            config.bar.thickness_logical_pixels,
            BarConfig::DEFAULT_THICKNESS_LOGICAL_PIXELS
        );
    }

    #[test]
    fn garbage_thickness_falls_back_to_default() {
        let config = parse_app_config("[bar]\nthickness_logical_pixels = banana\n").unwrap();
        assert_eq!(
            config.bar.thickness_logical_pixels,
            BarConfig::DEFAULT_THICKNESS_LOGICAL_PIXELS
        );
    }

    #[test]
    fn non_finite_thickness_falls_back_to_default() {
        let config = parse_app_config("[bar]\nthickness_logical_pixels = NaN\n").unwrap();
        assert_eq!(
            config.bar.thickness_logical_pixels,
            BarConfig::DEFAULT_THICKNESS_LOGICAL_PIXELS
        );
    }

    #[test]
    fn negative_thickness_clamps_to_minimum() {
        let config = parse_app_config("[bar]\nthickness_logical_pixels = -10\n").unwrap();
        assert_eq!(
            config.bar.thickness_logical_pixels,
            BarConfig::MINIMUM_THICKNESS_LOGICAL_PIXELS
        );
    }

    #[test]
    fn oversized_thickness_clamps_to_maximum() {
        let config = parse_app_config("[bar]\nthickness_logical_pixels = 100000\n").unwrap();
        assert_eq!(
            config.bar.thickness_logical_pixels,
            BarConfig::MAXIMUM_THICKNESS_LOGICAL_PIXELS
        );
    }

    #[test]
    fn zero_sample_interval_clamps_to_minimum() {
        let config = parse_app_config("[monitoring]\nsample_interval = 0\n").unwrap();
        assert_eq!(
            config.monitoring.sample_interval,
            Duration::from_millis(MonitoringConfig::MINIMUM_SAMPLE_INTERVAL_MILLISECONDS)
        );
    }

    #[test]
    fn garbage_sample_interval_falls_back_to_default() {
        let config = parse_app_config("[monitoring]\nsample_interval = soon\n").unwrap();
        assert_eq!(config.monitoring, MonitoringConfig::default());
    }

    #[test]
    fn blank_launcher_values_fall_back_to_defaults() {
        let config = parse_app_config("[launcher]\nlabel =\ntarget =\n").unwrap();
        assert_eq!(config.launcher, LauncherConfig::default());
    }

    #[test]
    fn unknown_docking_edge_falls_back_to_bottom() {
        let contents = format!("[{DISPLAY_ONE_DEVICE_NAME}]\nedge = sideways\nenabled = true\n");
        let config = parse_app_config(&contents).unwrap();
        let preference = config
            .docking
            .preference_for(DISPLAY_ONE_DEVICE_NAME)
            .expect("the monitor section is mapped to a preference");
        assert_eq!(preference.edge, DockEdge::Bottom);
        assert!(preference.enabled);
    }

    #[test]
    fn device_name_section_round_trips_backslashes() {
        // The section header on disk carries the raw backslashes; they must survive
        // parsing untouched so the preference correlates with the enumerated
        // monitor.
        let contents = format!("[{DISPLAY_ONE_DEVICE_NAME}]\nedge = left\nenabled = false\n");

        // Straight from the reader: the section name is the verbatim device name.
        let document = parse(&contents).unwrap();
        assert!(document.section(DISPLAY_ONE_DEVICE_NAME).is_some());

        // And through the mapping: the preference is keyed by that same name.
        let config = parse_app_config(&contents).unwrap();
        let preference = config
            .docking
            .preference_for(DISPLAY_ONE_DEVICE_NAME)
            .expect("the backslash-keyed section is mapped to a preference");
        assert_eq!(preference.monitor_device_name, DISPLAY_ONE_DEVICE_NAME);
        assert_eq!(preference.edge, DockEdge::Left);
        assert!(!preference.enabled);
    }

    #[test]
    fn crlf_and_lf_parse_identically() {
        let line_feed = "[bar]\nthickness_logical_pixels = 72\n";
        let carriage_return_line_feed = "[bar]\r\nthickness_logical_pixels = 72\r\n";
        assert_eq!(
            parse_app_config(line_feed).unwrap(),
            parse_app_config(carriage_return_line_feed).unwrap()
        );
    }

    #[test]
    fn leading_byte_order_mark_is_ignored() {
        let contents = "\u{FEFF}[bar]\nthickness_logical_pixels = 72\n";
        let config = parse_app_config(contents).unwrap();
        assert_eq!(config.bar.thickness_logical_pixels, 72.0);
    }

    #[test]
    fn comment_lines_are_ignored() {
        let contents = "# a full-line comment\n; a semicolon comment\n[bar]\nthickness_logical_pixels = 44\n";
        let config = parse_app_config(contents).unwrap();
        assert_eq!(config.bar.thickness_logical_pixels, 44.0);
    }

    #[test]
    fn fully_populated_file_maps_to_expected_config() {
        let contents = format!(
            "# Hexway configuration\n\
             [bar]\n\
             thickness_logical_pixels = 60\n\
             \n\
             [launcher]\n\
             label = Terminal\n\
             target = wt.exe\n\
             \n\
             [monitoring]\n\
             sample_interval = 500\n\
             \n\
             [{DISPLAY_ONE_DEVICE_NAME}]\n\
             edge = top\n\
             enabled = true\n\
             \n\
             [{DISPLAY_TWO_DEVICE_NAME}]\n\
             edge = left\n\
             enabled = false\n"
        );

        let mut docking = DockingConfiguration::new();
        docking.set_preference(MonitorDockingPreference::new(
            DISPLAY_ONE_DEVICE_NAME.to_owned(),
            DockEdge::Top,
            true,
        ));
        docking.set_preference(MonitorDockingPreference::new(
            DISPLAY_TWO_DEVICE_NAME.to_owned(),
            DockEdge::Left,
            false,
        ));

        let expected = AppConfig {
            bar: BarConfig {
                thickness_logical_pixels: 60.0,
            },
            docking,
            launcher: LauncherConfig {
                label: "Terminal".to_owned(),
                target: "wt.exe".to_owned(),
            },
            monitoring: MonitoringConfig {
                sample_interval: Duration::from_millis(500),
            },
        };

        assert_eq!(parse_app_config(&contents).unwrap(), expected);
    }

    #[test]
    fn unterminated_section_header_is_a_parse_error() {
        assert!(matches!(
            parse("[bar\n"),
            Err(Error::UnterminatedSectionHeader { line_number: 1 })
        ));
    }

    #[test]
    fn line_without_assignment_is_a_parse_error() {
        assert!(matches!(
            parse("not an entry\n"),
            Err(Error::EntryOutsideAssignment { line_number: 1 })
        ));
    }

    #[test]
    fn assignment_without_key_is_a_parse_error() {
        assert!(matches!(
            parse("= orphan value\n"),
            Err(Error::EntryWithEmptyKey { line_number: 1 })
        ));
    }
}
