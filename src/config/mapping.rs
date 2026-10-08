//! The typed mapping from a parsed `config.ini` document to `ConfigFile`. Each
//! section is mapped by its class; an unknown section is reported and dropped.
//! The mapping is fail-soft: a missing key is left to the next layer or its
//! default, a present-but-broken value is reported and left out, and every
//! unknown key is reported. The look keys go through the shared key table.

// -- Std Imports --
use std::time::Duration;

// -- Crate Imports --
use super::config_file::{
    ConfigFile, LauncherConfig, LauncherEntry, MonitoringConfig, ScreenSection,
};
use super::diagnostic::{Diagnostic, DiagnosticKind};
use super::docking::DockEdge;
use super::ini::{IniDocument, IniSection};
use super::look::{
    BarForm, BarWidth, KEY_FORM, KEY_THICKNESS, KEY_WIDTH, LayerSource, LookLayer,
    read_colors_section, read_look_section, read_start_section, read_thickness,
};
use super::hives::read_hives_section;
use super::records::is_record_name;
use super::windows::{KEY_WINDOW_SCOPE, WindowScope, read_window_list_section};
use super::section_class::{
    LAUNCHER_SECTION_PREFIX, SECTION_MONITORING, SectionClass, classify_section,
};
use super::values::{
    clamp_reported, edge_name, non_empty_value, parse_bool, parse_edge, parse_milliseconds,
    read_value, report_unknown_keys,
};

// #######################
// # Config file mapping #
// #######################

// The keys each kind of section knows. Any other key is reported and ignored.
const KEY_LABEL: &str = "label";
const KEY_TARGET: &str = "target";
const KEY_SAMPLE_INTERVAL: &str = "sample_interval";
const KEY_EDGE: &str = "edge";
const KEY_ENABLED: &str = "enabled";

const MONITORING_KEYS: &[&str] = &[KEY_SAMPLE_INTERVAL];
const LAUNCHER_KEYS: &[&str] = &[KEY_LABEL, KEY_TARGET];
const MONITOR_KEYS: &[&str] = &[
    KEY_EDGE,
    KEY_ENABLED,
    KEY_FORM,
    KEY_THICKNESS,
    KEY_WIDTH,
    KEY_WINDOW_SCOPE,
];

// The section earlier versions kept the bar's thickness in.
const RETIRED_BAR_SECTION: &str = "bar";

// What a monitor section's invalid bar key falls back to: the `[look]` value.
const INHERITED_FROM_LOOK: &str = "[look]";

/// Map a parsed document into the typed config, field by field, reporting every
/// unknown section, unknown key, and value that falls back.
pub(super) fn map_document(
    document: &IniDocument,
    diagnostics: &mut Vec<Diagnostic>,
) -> ConfigFile {
    let mut look = LookLayer::default();
    let mut screens: Vec<ScreenSection> = Vec::new();
    let mut launcher_entries: Vec<LauncherEntry> = Vec::new();

    for section in document.sections() {
        match classify_section(&section.name) {
            SectionClass::Look => {
                read_look_section(section, LayerSource::ConfigFile, &mut look, diagnostics);
            }
            SectionClass::Colors => {
                read_colors_section(section, LayerSource::ConfigFile, &mut look, diagnostics);
            }
            SectionClass::Start => {
                read_start_section(section, LayerSource::ConfigFile, &mut look, diagnostics);
            }
            SectionClass::WindowList => read_window_list_section(
                section,
                LayerSource::ConfigFile,
                &mut look.window_list,
                diagnostics,
            ),
            SectionClass::Hives => {
                read_hives_section(section, LayerSource::ConfigFile, &mut look.hives, diagnostics);
            }
            // The scalar section is mapped on its own below.
            SectionClass::Monitoring => report_unknown_keys(section, MONITORING_KEYS, diagnostics),
            class @ (SectionClass::BareLauncher | SectionClass::NamedLauncher) => {
                report_unknown_keys(section, LAUNCHER_KEYS, diagnostics);
                let is_bare = class == SectionClass::BareLauncher;
                if let Some(entry) = map_launcher_entry(section, is_bare, diagnostics) {
                    launcher_entries.push(entry);
                }
            }
            SectionClass::Monitor => {
                report_unknown_keys(section, MONITOR_KEYS, diagnostics);
                // The reader already dropped a second section naming the same
                // screen, so each screen has at most one.
                screens.push(map_screen_section(section, diagnostics));
            }
            SectionClass::Unknown => {
                let name = section.name.clone();
                let kind = if name.eq_ignore_ascii_case(RETIRED_BAR_SECTION) {
                    DiagnosticKind::RetiredBarSection { name }
                } else if is_record_name(&name) {
                    DiagnosticKind::RecordInConfigFile { name }
                } else {
                    DiagnosticKind::UnknownSection { name }
                };
                diagnostics.push(Diagnostic::new(section.line_number, kind));
            }
        }
    }

    let launcher = LauncherConfig {
        entries: launcher_entries,
    };

    ConfigFile {
        look,
        screens,
        launcher,
        monitoring: map_monitoring(document.section(SECTION_MONITORING), diagnostics),
    }
}

/// Map one launcher section into an entry, or `None` when it carries nothing to
/// launch. The bare `[launcher]` and the named `[launcher.<name>]` forms differ
/// only in how a missing value is filled:
///
/// - The bare `[launcher]` is the earlier single-launcher form and keeps its
///   full back-compat: a blank or missing label and target both fall back to the
///   shipped defaults, so it always yields exactly one entry.
/// - A named `[launcher.<name>]` requires a target (a row that opens nothing is
///   dropped rather than drawn as a dead button) and defaults its label to the
///   `<name>` after `launcher.`.
fn map_launcher_entry(
    section: &IniSection,
    is_bare: bool,
    diagnostics: &mut Vec<Diagnostic>,
) -> Option<LauncherEntry> {
    let label_value = non_empty_value(section, KEY_LABEL);
    let target_value = non_empty_value(section, KEY_TARGET);

    if is_bare {
        return Some(LauncherEntry {
            section_name: section.name.clone(),
            label: label_value.unwrap_or_else(|| LauncherEntry::DEFAULT_LABEL.to_owned()),
            target: target_value.unwrap_or_else(|| LauncherEntry::DEFAULT_TARGET.to_owned()),
        });
    }
    let Some(target) = target_value else {
        diagnostics.push(Diagnostic::new(
            section.line_number,
            DiagnosticKind::LauncherWithoutTarget {
                section: section.name.clone(),
            },
        ));
        return None;
    };
    let label = label_value.unwrap_or_else(|| default_launcher_label(&section.name));
    Some(LauncherEntry {
        section_name: section.name.clone(),
        label,
        target,
    })
}

/// The default label for a named launcher section: the text after `launcher.`
/// in its own case (`[LAUNCHER.Terminal]` -> "Terminal"), falling back to the
/// shipped default for the degenerate empty suffix. Cut by length, since the
/// classifier already matched the prefix ignoring case.
fn default_launcher_label(section_name: &str) -> String {
    section_name
        .get(LAUNCHER_SECTION_PREFIX.len()..)
        .filter(|suffix| !suffix.is_empty())
        .unwrap_or(LauncherEntry::DEFAULT_LABEL)
        .to_owned()
}

/// Map the `[monitoring]` section, reading the interval as whole milliseconds and
/// clamping it away from a busy-spin floor, falling back to the default when it is
/// absent or unparseable.
fn map_monitoring(
    section: Option<&IniSection>,
    diagnostics: &mut Vec<Diagnostic>,
) -> MonitoringConfig {
    let default = MonitoringConfig::DEFAULT_SAMPLE_INTERVAL_MILLISECONDS;
    let milliseconds = section
        .and_then(|section| {
            let (value, entry) = read_value(
                section,
                KEY_SAMPLE_INTERVAL,
                parse_milliseconds,
                default,
                diagnostics,
            )?;
            Some(clamp_reported(
                section,
                entry,
                value,
                MonitoringConfig::MINIMUM_SAMPLE_INTERVAL_MILLISECONDS,
                MonitoringConfig::MAXIMUM_SAMPLE_INTERVAL_MILLISECONDS,
                diagnostics,
            ))
        })
        .unwrap_or(default);
    MonitoringConfig {
        sample_interval: Duration::from_millis(milliseconds),
    }
}

/// Map a monitor section into its screen's bar keys. An invalid edge reads as
/// the bottom and an invalid `enabled` as true, as an absent one does; an
/// invalid form, thickness, or width takes the `[look]` value.
fn map_screen_section(section: &IniSection, diagnostics: &mut Vec<Diagnostic>) -> ScreenSection {
    let mut screen = ScreenSection::new(section.name.clone());
    screen.edge = read_value(
        section,
        KEY_EDGE,
        parse_edge,
        edge_name(DockEdge::DEFAULT),
        diagnostics,
    )
    .map(|(edge, _)| edge);
    screen.enabled =
        read_value(section, KEY_ENABLED, parse_bool, true, diagnostics).map(|(enabled, _)| enabled);
    screen.form = read_value(section, KEY_FORM, BarForm::parse, INHERITED_FROM_LOOK, diagnostics)
        .map(|(form, _)| form);
    screen.thickness_logical_pixels =
        read_thickness(section, KEY_THICKNESS, INHERITED_FROM_LOOK, diagnostics);
    screen.width = read_value(section, KEY_WIDTH, BarWidth::parse, INHERITED_FROM_LOOK, diagnostics)
        .map(|(width, _)| width);
    screen.window_scope = read_value(
        section,
        KEY_WINDOW_SCOPE,
        WindowScope::parse,
        "[window_list] scope",
        diagnostics,
    )
    .map(|(scope, _)| scope);
    screen
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::super::decode::{UndecodableFile, decode};
    use super::super::ini;
    use super::{
        BarForm, BarWidth, ConfigFile, Diagnostic, DiagnosticKind, DockEdge, IniDocument,
        LauncherConfig, LauncherEntry, LookLayer, MonitoringConfig, ScreenSection, map_document,
    };
    use crate::config::look::{AccentSeed, AccentSetting, BarStyle, Detail, Details, LookPreset};
    use std::time::Duration;

    // The raw device name a monitor section is keyed by, backslashes and all:
    // exactly the `[\\.\DISPLAY1]` form the platform reports.
    const DISPLAY_ONE_DEVICE_NAME: &str = "\\\\.\\DISPLAY1";
    const DISPLAY_TWO_DEVICE_NAME: &str = "\\\\.\\DISPLAY2";

    // Decode, read, and map text, discarding the diagnostics.
    fn parse_app_config(contents: &str) -> Result<ConfigFile, UndecodableFile> {
        let text = decode(contents.as_bytes())?;
        let document = ini::parse(&text, &mut Vec::new());
        Ok(map_document(&document, &mut Vec::new()))
    }

    // Decode and read text into a document, discarding the diagnostics.
    fn parse(contents: &str) -> Result<IniDocument, UndecodableFile> {
        let text = decode(contents.as_bytes())?;
        Ok(ini::parse(&text, &mut Vec::new()))
    }

    // Decode, read, and map bytes, returning the diagnostics in line order.
    fn read_config(bytes: &[u8]) -> (ConfigFile, Vec<Diagnostic>) {
        let text = decode(bytes).expect("the fixture decodes");
        let mut diagnostics = Vec::new();
        let document = ini::parse(&text, &mut diagnostics);
        let config = map_document(&document, &mut diagnostics);
        diagnostics.sort_by_key(|diagnostic| diagnostic.line_number);
        (config, diagnostics)
    }

    #[test]
    fn empty_file_yields_defaults() {
        assert_eq!(parse_app_config("").unwrap(), ConfigFile::default());
    }

    #[test]
    fn sections_without_keys_yield_defaults() {
        let contents = "[look]\n[colors]\n[launcher]\n[monitoring]\n";
        let bare_launcher = LauncherEntry {
            section_name: "launcher".to_owned(),
            label: LauncherEntry::DEFAULT_LABEL.to_owned(),
            target: LauncherEntry::DEFAULT_TARGET.to_owned(),
        };
        let expected = ConfigFile {
            launcher: LauncherConfig {
                entries: vec![bare_launcher],
            },
            ..ConfigFile::default()
        };
        assert_eq!(parse_app_config(contents).unwrap(), expected);
    }

    #[test]
    fn missing_thickness_key_leaves_it_to_the_next_layer() {
        let config = parse_app_config("[look]\n").unwrap();
        assert_eq!(config.look.thickness_logical_pixels, None);
    }

    #[test]
    fn unparseable_thickness_leaves_it_to_the_next_layer() {
        for value in ["banana", "NaN", "inf", "-inf"] {
            let contents = format!("[look]\nthickness = {value}\n");
            let (config, diagnostics) = read_config(contents.as_bytes());
            assert_eq!(config.look.thickness_logical_pixels, None, "{value}");
            assert_eq!(diagnostics.len(), 1, "{value}");
        }
    }

    #[test]
    fn out_of_range_thickness_is_kept_as_written_and_reported() {
        for (value, used) in [("-10", "16"), ("300", "256"), ("100000", "256")] {
            let contents = format!("[look]\nthickness = {value}\n");
            let (config, diagnostics) = read_config(contents.as_bytes());
            let written: f32 = value.parse().unwrap();
            assert_eq!(config.look.thickness_logical_pixels, Some(written));
            let messages: Vec<String> = diagnostics.iter().map(ToString::to_string).collect();
            assert_eq!(
                messages,
                vec![format!("line 2: [look] thickness {value} is outside 16-256; using {used}")]
            );
        }
        let (config, diagnostics) = read_config(b"[look]\nthickness = 40.5\n");
        assert_eq!(config.look.thickness_logical_pixels, Some(40.5));
        assert!(diagnostics.is_empty());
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
        // The bare `[launcher]` keeps its full back-compat: blank label and target
        // both fall back to the shipped defaults.
        let config = parse_app_config("[launcher]\nlabel =\ntarget =\n").unwrap();
        assert_eq!(
            config.launcher.entries,
            vec![LauncherEntry {
                section_name: "launcher".to_owned(),
                label: LauncherEntry::DEFAULT_LABEL.to_owned(),
                target: LauncherEntry::DEFAULT_TARGET.to_owned(),
            }]
        );
    }

    #[test]
    fn bare_launcher_section_maps_to_single_entry() {
        let config = parse_app_config("[launcher]\nlabel = Terminal\ntarget = wt.exe\n").unwrap();
        assert_eq!(
            config.launcher.entries,
            vec![LauncherEntry {
                section_name: "launcher".to_owned(),
                label: "Terminal".to_owned(),
                target: "wt.exe".to_owned(),
            }]
        );
    }

    #[test]
    fn named_launcher_sections_map_to_entries_in_file_order() {
        // Two named entries: the first omits its label, so it defaults to the
        // section-name suffix ("Files"); the second names its own. File order is
        // display order.
        let contents = "[launcher.Files]\n\
                        target = explorer.exe\n\
                        \n\
                        [launcher.Terminal]\n\
                        label = Windows Terminal\n\
                        target = wt.exe\n";
        let config = parse_app_config(contents).unwrap();
        assert_eq!(
            config.launcher.entries,
            vec![
                LauncherEntry {
                    section_name: "launcher.Files".to_owned(),
                    label: "Files".to_owned(),
                    target: "explorer.exe".to_owned(),
                },
                LauncherEntry {
                    section_name: "launcher.Terminal".to_owned(),
                    label: "Windows Terminal".to_owned(),
                    target: "wt.exe".to_owned(),
                },
            ]
        );
    }

    #[test]
    fn named_launcher_entry_without_target_is_dropped() {
        // A named entry with a blank target opens nothing, so it is dropped; the
        // valid entry beside it survives.
        let contents = "[launcher.Broken]\n\
                        label = Nope\n\
                        target =\n\
                        \n\
                        [launcher.Good]\n\
                        target = wt.exe\n";
        let config = parse_app_config(contents).unwrap();
        assert_eq!(
            config.launcher.entries,
            vec![LauncherEntry {
                section_name: "launcher.Good".to_owned(),
                label: "Good".to_owned(),
                target: "wt.exe".to_owned(),
            }]
        );
    }

    #[test]
    fn all_target_less_launcher_sections_yield_no_entries() {
        // Named launcher sections that all lack a target, with no bare `[launcher]`
        // fallback, leave an empty list: the user opted out of the default rather
        // than silently getting it back.
        let config = parse_app_config("[launcher.Broken]\nlabel = Nope\n").unwrap();
        assert!(config.launcher.entries.is_empty());
    }

    #[test]
    fn launcher_section_is_not_a_monitor_section() {
        // A `[launcher.Files]` header is classified as a launcher entry, never as a
        // monitor section for the bogus name "launcher.Files".
        let config = parse_app_config("[launcher.Files]\ntarget = explorer.exe\n").unwrap();
        assert_eq!(
            config.launcher.entries,
            vec![LauncherEntry {
                section_name: "launcher.Files".to_owned(),
                label: "Files".to_owned(),
                target: "explorer.exe".to_owned(),
            }]
        );
        assert!(config.screen_section("launcher.Files").is_none());
    }

    #[test]
    fn unknown_edge_is_left_to_the_default() {
        let contents = format!("[{DISPLAY_ONE_DEVICE_NAME}]\nedge = sideways\nenabled = true\n");
        let config = parse_app_config(&contents).unwrap();
        let preference = config
            .screen_section(DISPLAY_ONE_DEVICE_NAME)
            .expect("the monitor section is mapped");
        assert_eq!(preference.edge, None);
        assert_eq!(preference.enabled, Some(true));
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
            .screen_section(DISPLAY_ONE_DEVICE_NAME)
            .expect("the backslash-keyed section is mapped");
        assert_eq!(preference.device_name, DISPLAY_ONE_DEVICE_NAME);
        assert_eq!(preference.edge, Some(DockEdge::Left));
        assert_eq!(preference.enabled, Some(false));
    }

    #[test]
    fn crlf_and_lf_parse_identically() {
        let line_feed = "[look]\nthickness = 72\n";
        let carriage_return_line_feed = "[look]\r\nthickness = 72\r\n";
        assert_eq!(
            parse_app_config(line_feed).unwrap(),
            parse_app_config(carriage_return_line_feed).unwrap()
        );
    }

    #[test]
    fn leading_byte_order_mark_is_ignored() {
        let contents = "\u{FEFF}[look]\nthickness = 72\n";
        let config = parse_app_config(contents).unwrap();
        assert_eq!(config.look.thickness_logical_pixels, Some(72.0));
    }

    #[test]
    fn comment_lines_are_ignored() {
        let contents = "# a full-line comment\n; a semicolon comment\n[look]\nthickness = 44\n";
        let config = parse_app_config(contents).unwrap();
        assert_eq!(config.look.thickness_logical_pixels, Some(44.0));
    }

    #[test]
    fn fully_populated_file_maps_to_expected_config() {
        let contents = format!(
            "# Hexway configuration\n\
             [look]\n\
             preset = bridge\n\
             form = islands\n\
             bar_style = console\n\
             details = caps_labels\n\
             thickness = 60\n\
             width = wide\n\
             \n\
             [colors]\n\
             accent = #3CC4D8\n\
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
             enabled = false\n\
             form = docked\n\
             thickness = 40\n\
             width = slim\n"
        );

        let expected = ConfigFile {
            look: LookLayer {
                preset: Some(LookPreset::Bridge),
                form: Some(BarForm::Islands),
                bar_style: Some(BarStyle::Console),
                details: Some(Details::NONE.with(Detail::CapsLabels)),
                thickness_logical_pixels: Some(60.0),
                width: Some(BarWidth::Wide),
                accent: Some(AccentSetting {
                    seed: AccentSeed::Custom {
                        red: 0x3C,
                        green: 0xC4,
                        blue: 0xD8,
                    },
                    line_number: 11,
                }),
                start_style: None,
                start_hotkey: None,
                start_lock_layout: None,
                start_band: None,
                ..LookLayer::default()
            },
            screens: vec![
                ScreenSection {
                    edge: Some(DockEdge::Top),
                    enabled: Some(true),
                    ..ScreenSection::new(DISPLAY_ONE_DEVICE_NAME.to_owned())
                },
                ScreenSection {
                    edge: Some(DockEdge::Left),
                    enabled: Some(false),
                    form: Some(BarForm::Docked),
                    thickness_logical_pixels: Some(40.0),
                    width: Some(BarWidth::Slim),
                    ..ScreenSection::new(DISPLAY_TWO_DEVICE_NAME.to_owned())
                },
            ],
            launcher: LauncherConfig {
                entries: vec![LauncherEntry {
                    section_name: "launcher".to_owned(),
                    label: "Terminal".to_owned(),
                    target: "wt.exe".to_owned(),
                }],
            },
            monitoring: MonitoringConfig {
                sample_interval: Duration::from_millis(500),
            },
        };

        assert_eq!(parse_app_config(&contents).unwrap(), expected);
    }

    #[test]
    fn misspelled_section_is_reported_not_a_monitor() {
        let (config, diagnostics) = read_config(b"[bra]\nthickness_logical_pixels = 60\n");
        assert_eq!(
            config.look.thickness_logical_pixels,
            None
        );
        assert!(config.screen_section("bra").is_none());
        assert_eq!(
            diagnostics,
            vec![Diagnostic::new(
                1,
                DiagnosticKind::UnknownSection {
                    name: "bra".to_owned(),
                },
            )]
        );
    }

    #[test]
    fn known_section_names_ignore_case() {
        let (config, diagnostics) =
            read_config(b"[LOOK]\nthickness = 60\n[Monitoring]\nsample_interval = 500\n");
        assert_eq!(config.look.thickness_logical_pixels, Some(60.0));
        assert_eq!(
            config.monitoring.sample_interval,
            Duration::from_millis(500)
        );
        assert!(diagnostics.is_empty());
    }

    #[test]
    fn launcher_prefix_ignores_case_and_keeps_label_case() {
        let (config, diagnostics) = read_config(b"[Launcher.Terminal]\ntarget = wt.exe\n");
        assert_eq!(
            config.launcher.entries,
            vec![LauncherEntry {
                section_name: "Launcher.Terminal".to_owned(),
                label: "Terminal".to_owned(),
                target: "wt.exe".to_owned(),
            }]
        );
        assert!(diagnostics.is_empty());
    }

    #[test]
    fn keys_ignore_case() {
        let (config, diagnostics) = read_config(b"[look]\nTHICKNESS = 60\n");
        assert_eq!(config.look.thickness_logical_pixels, Some(60.0));
        assert!(diagnostics.is_empty());
    }

    #[test]
    fn unknown_key_is_reported() {
        let (config, diagnostics) = read_config(b"[look]\nthicknes = 60\n");
        assert_eq!(
            config.look.thickness_logical_pixels,
            None
        );
        assert_eq!(
            diagnostics,
            vec![Diagnostic::new(
                2,
                DiagnosticKind::UnknownKey {
                    section: "look".to_owned(),
                    key: "thicknes".to_owned(),
                },
            )]
        );
    }

    #[test]
    fn monitor_section_requires_device_name_shape() {
        for name in [
            "DISPLAY1",
            "\\\\.\\DISPLAY",
            "\\\\.\\DISPLAY1x",
            "\\\\\\\\.\\\\DISPLAY1",
        ] {
            let contents = format!("[{name}]\nedge = top\n");
            let (config, diagnostics) = read_config(contents.as_bytes());
            assert!(config.screen_section(name).is_none(), "{name}");
            assert_eq!(
                diagnostics,
                vec![Diagnostic::new(
                    1,
                    DiagnosticKind::UnknownSection {
                        name: name.to_owned(),
                    },
                )],
                "{name}"
            );
        }
    }

    #[test]
    fn multi_digit_monitor_is_a_monitor() {
        let (config, diagnostics) = read_config(b"[\\\\.\\DISPLAY12]\nedge = top\n");
        let preference = config
            .screen_section("\\\\.\\DISPLAY12")
            .expect("a multi-digit device name is a monitor");
        assert_eq!(preference.edge, Some(DockEdge::Top));
        assert!(diagnostics.is_empty());
    }

    #[test]
    fn monitor_device_name_matches_ignoring_case() {
        let (config, _) = read_config(b"[\\\\.\\display1]\nedge = top\n");
        let preference = config
            .screen_section(DISPLAY_ONE_DEVICE_NAME)
            .expect("the lookup ignores case");
        assert_eq!(preference.edge, Some(DockEdge::Top));
        assert_eq!(preference.enabled, None);
    }

    #[test]
    fn launcher_without_target_is_reported() {
        let (config, diagnostics) = read_config(b"[launcher.A]\nlabel = A\n");
        assert!(config.launcher.entries.is_empty());
        assert_eq!(
            diagnostics,
            vec![Diagnostic::new(
                1,
                DiagnosticKind::LauncherWithoutTarget {
                    section: "launcher.A".to_owned(),
                },
            )]
        );
    }

    #[test]
    fn every_dropped_launcher_keeps_the_default_entry() {
        let (config, diagnostics) =
            read_config(b"[launcher.A]\nnonsense\n[launcher.B\ntarget = b.exe\n");
        assert_eq!(config.launcher, LauncherConfig::default());
        assert_eq!(diagnostics.len(), 2);
    }

    #[test]
    fn booleans_accept_every_spelling() {
        let spellings = [
            ("true", true),
            ("Yes", true),
            ("ON", true),
            ("1", true),
            ("FALSE", false),
            ("no", false),
            ("Off", false),
            ("0", false),
        ];
        for (spelling, expected) in spellings {
            let contents = format!("[{DISPLAY_ONE_DEVICE_NAME}]\nenabled = {spelling}\n");
            let (config, diagnostics) = read_config(contents.as_bytes());
            let preference = config
                .screen_section(DISPLAY_ONE_DEVICE_NAME)
                .expect("the monitor section is mapped");
            assert_eq!(preference.enabled, Some(expected), "{spelling}");
            assert!(diagnostics.is_empty(), "{spelling}");
        }
    }

    #[test]
    fn invalid_value_is_reported_with_its_fallback() {
        let contents = format!("[{DISPLAY_ONE_DEVICE_NAME}]\nedge = sideways\nenabled = maybe\n");
        let (config, diagnostics) = read_config(contents.as_bytes());
        let preference = config
            .screen_section(DISPLAY_ONE_DEVICE_NAME)
            .expect("the monitor section is mapped");
        assert_eq!(preference.edge, None);
        assert_eq!(preference.enabled, None);
        let messages: Vec<String> = diagnostics.iter().map(ToString::to_string).collect();
        assert_eq!(
            messages,
            vec![
                format!(
                    "line 2: [{DISPLAY_ONE_DEVICE_NAME}] edge 'sideways' is not top, bottom, \
                     left, or right; using bottom"
                ),
                format!(
                    "line 3: [{DISPLAY_ONE_DEVICE_NAME}] enabled 'maybe' is not true, false, \
                     yes, no, on, off, 1, or 0; using true"
                ),
            ]
        );
    }

    #[test]
    fn invalid_monitor_bar_keys_inherit_from_look() {
        let contents = format!(
            "[{DISPLAY_ONE_DEVICE_NAME}]\nform = isles\nthickness = thick\nwidth = huge\nvisibility = always\n"
        );
        let (config, diagnostics) = read_config(contents.as_bytes());
        let screen = config
            .screen_section(DISPLAY_ONE_DEVICE_NAME)
            .expect("the monitor section is mapped");
        assert_eq!(screen.form, None);
        assert_eq!(screen.thickness_logical_pixels, None);
        assert_eq!(screen.width, None);
        let messages: Vec<String> = diagnostics.iter().map(ToString::to_string).collect();
        assert_eq!(
            messages,
            vec![
                format!("line 2: [{DISPLAY_ONE_DEVICE_NAME}] form 'isles' is not docked or islands; using [look]"),
                format!("line 3: [{DISPLAY_ONE_DEVICE_NAME}] thickness 'thick' is not a number; using [look]"),
                format!("line 4: [{DISPLAY_ONE_DEVICE_NAME}] width 'huge' is not slim or wide; using [look]"),
                format!("line 5: [{DISPLAY_ONE_DEVICE_NAME}] has no setting 'visibility'; ignored"),
            ]
        );
    }

    #[test]
    fn invalid_look_values_name_the_next_layer() {
        let (config, diagnostics) = read_config(
            b"[look]\npreset = fancy\nform = isles\ndetails = hexagons, caps_labels\n\
              [colors]\naccent = #3CC\n",
        );
        assert_eq!(config.look.preset, None);
        assert_eq!(config.look.form, None);
        assert_eq!(config.look.details, Some(Details::NONE.with(Detail::CapsLabels)));
        assert_eq!(config.look.accent, None);
        let messages: Vec<String> = diagnostics.iter().map(ToString::to_string).collect();
        assert_eq!(
            messages,
            vec![
                "line 2: [look] preset 'fancy' is not corridor, bridge, dock, night_shift, \
                 deep_space, or mono; using settings.ini or corridor",
                "line 3: [look] form 'isles' is not docked or islands; using settings.ini or the preset",
                "line 4: [look] details 'hexagons' is not a known detail; ignored",
                "line 6: [colors] accent '#3CC' is not corridor, signal, ion, verdant, nebula, mono, \
                 or a #RRGGBB colour; using settings.ini or the preset",
            ]
        );
    }

    #[test]
    fn a_hash_accent_is_a_value_not_a_comment() {
        let (config, diagnostics) = read_config(b"[colors]\naccent = #3CC4D8\n");
        assert!(diagnostics.is_empty());
        assert_eq!(
            config.look.accent.map(|accent| accent.seed),
            Some(AccentSeed::Custom {
                red: 0x3C,
                green: 0xC4,
                blue: 0xD8
            })
        );
    }

    #[test]
    fn the_retired_bar_section_points_to_its_new_home() {
        let (config, diagnostics) = read_config(b"[Bar]\nthickness_logical_pixels = 60\n");
        assert_eq!(config, ConfigFile::default());
        let messages: Vec<String> = diagnostics.iter().map(ToString::to_string).collect();
        assert_eq!(
            messages,
            vec!["line 1: [Bar] moved: the bar's thickness is now [look] thickness; ignored"]
        );
        let (_, other) = read_config(b"[bars]\n");
        assert!(matches!(other[0].kind, DiagnosticKind::UnknownSection { .. }));
    }

    #[test]
    fn utf16_file_maps_like_utf8() {
        let contents = format!(
            "[look]\r\nthickness = 60\r\n[launcher.Terminal]\r\n\
             label = Windows Terminal\r\ntarget = wt.exe\r\n[monitoring]\r\n\
             sample_interval = 500\r\n[{DISPLAY_TWO_DEVICE_NAME}]\r\nedge = left\r\n\
             enabled = false\r\n"
        );
        let (expected, _) = read_config(contents.as_bytes());
        let little_endian: Vec<u8> = [0xFF, 0xFE]
            .into_iter()
            .chain(contents.encode_utf16().flat_map(u16::to_le_bytes))
            .collect();
        let big_endian: Vec<u8> = [0xFE, 0xFF]
            .into_iter()
            .chain(contents.encode_utf16().flat_map(u16::to_be_bytes))
            .collect();
        for bytes in [little_endian, big_endian] {
            let (config, diagnostics) = read_config(&bytes);
            assert_eq!(config, expected);
            assert!(diagnostics.is_empty());
        }
        assert_eq!(expected.look.thickness_logical_pixels, Some(60.0));
    }

    #[test]
    fn ansi_label_drops_only_its_launcher() {
        let (config, diagnostics) = read_config(
            b"[launcher.A]\ntarget = a.exe\n[launcher.B]\nlabel = Biblioth\xE8que\n\
              target = b.exe\n[launcher.C]\ntarget = c.exe\n",
        );
        let targets: Vec<&str> = config
            .launcher
            .entries
            .iter()
            .map(|entry| entry.target.as_str())
            .collect();
        assert_eq!(targets, vec!["a.exe", "c.exe"]);
        assert_eq!(diagnostics.len(), 1);
        assert_eq!(diagnostics[0].line_number, 4);
        assert!(matches!(
            diagnostics[0].kind,
            DiagnosticKind::UndecodableLine { .. }
        ));
    }

    #[test]
    fn lone_carriage_return_file_parses() {
        let (config, diagnostics) = read_config(b"[look]\rthickness = 72\r");
        assert_eq!(config.look.thickness_logical_pixels, Some(72.0));
        assert!(diagnostics.is_empty());
    }

    #[test]
    fn line_numbers_count_lone_carriage_returns() {
        let (_, diagnostics) = read_config(b"[look]\rnonsense\r");
        assert_eq!(diagnostics.len(), 1);
        assert_eq!(diagnostics[0].line_number, 2);
        assert!(matches!(
            diagnostics[0].kind,
            DiagnosticKind::MissingAssignment { .. }
        ));
    }

    #[test]
    fn duplicate_section_first_wins() {
        let (config, diagnostics) = read_config(
            b"[look]\nthickness = 60\n[Look]\nthickness = 80\n",
        );
        assert_eq!(config.look.thickness_logical_pixels, Some(60.0));
        assert_eq!(
            diagnostics,
            vec![Diagnostic::new(
                3,
                DiagnosticKind::DuplicateSection {
                    name: "Look".to_owned(),
                    first_line_number: 1,
                },
            )]
        );
    }

    #[test]
    fn duplicate_key_first_wins() {
        let (config, diagnostics) =
            read_config(b"[look]\nthickness = 60\nTHICKNESS = 80\n");
        assert_eq!(config.look.thickness_logical_pixels, Some(60.0));
        assert_eq!(
            diagnostics,
            vec![Diagnostic::new(
                3,
                DiagnosticKind::DuplicateKey {
                    section: "look".to_owned(),
                    key: "THICKNESS".to_owned(),
                    first_line_number: 2,
                },
            )]
        );
    }

    #[test]
    fn duplicate_monitor_section_first_wins() {
        let (config, diagnostics) =
            read_config(b"[\\\\.\\DISPLAY1]\nedge = top\n[\\\\.\\display1]\nedge = left\n");
        let preference = config
            .screen_section(DISPLAY_ONE_DEVICE_NAME)
            .expect("the first monitor section is mapped");
        assert_eq!(preference.edge, Some(DockEdge::Top));
        assert_eq!(diagnostics.len(), 1);
        assert_eq!(diagnostics[0].line_number, 3);
        assert!(matches!(
            diagnostics[0].kind,
            DiagnosticKind::DuplicateSection {
                first_line_number: 1,
                ..
            }
        ));
    }

    #[test]
    fn duplicate_launcher_section_first_wins() {
        let (config, diagnostics) =
            read_config(b"[launcher.A]\ntarget = a.exe\n[launcher.a]\ntarget = b.exe\n");
        assert_eq!(
            config.launcher.entries,
            vec![LauncherEntry {
                section_name: "launcher.A".to_owned(),
                label: "A".to_owned(),
                target: "a.exe".to_owned(),
            }]
        );
        assert_eq!(diagnostics.len(), 1);
        assert_eq!(diagnostics[0].line_number, 3);
        assert!(matches!(
            diagnostics[0].kind,
            DiagnosticKind::DuplicateSection { .. }
        ));
    }

    #[test]
    fn broken_first_section_still_claims_its_name() {
        let (config, diagnostics) =
            read_config(b"[look]\nnonsense\n[look]\nthickness = 80\n");
        assert_eq!(
            config.look.thickness_logical_pixels,
            None
        );
        let lines: Vec<usize> = diagnostics
            .iter()
            .map(|diagnostic| diagnostic.line_number)
            .collect();
        assert_eq!(lines, vec![2, 3]);
        assert!(matches!(
            diagnostics[0].kind,
            DiagnosticKind::MissingAssignment { .. }
        ));
        assert!(matches!(
            diagnostics[1].kind,
            DiagnosticKind::DuplicateSection { .. }
        ));
    }

    #[test]
    fn dropped_section_equals_deleted_section() {
        let base: &[u8] = b"[look]\nthickness = 60\n[launcher.A]\ntarget = a.exe\n";
        let faulty_sections: [&[u8]; 8] = [
            b"[monitoring]\nsample_interval 500\n",
            b"[monitoring\nsample_interval = 500\n",
            b"[look]\nthickness = 80\n",
            b"[bra]\nthickness_logical_pixels = 80\n",
            b"[launcher.C]\nlabel = Caf\xE9\ntarget = c.exe\n",
            b"[launcher.Caf\xE9]\ntarget = c.exe\n",
            b"[launcher.C]\n= c.exe\n",
            b"[\\\\.\\DISPLAY2]\nedge = top\nenabled false\n",
        ];
        let (expected, _) = read_config(base);
        for faulty_section in faulty_sections {
            let (config, diagnostics) = read_config(&[base, faulty_section].concat());
            let shown = String::from_utf8_lossy(faulty_section);
            assert_eq!(config, expected, "{shown}");
            assert!(!diagnostics.is_empty(), "{shown}");
        }
    }

    #[test]
    fn example_file_is_ascii() {
        assert!(include_bytes!("../../config.example.ini").is_ascii());
    }

    #[test]
    fn example_file_loads_without_diagnostics() {
        let (config, diagnostics) = read_config(include_bytes!("../../config.example.ini"));
        let expected = ConfigFile {
            launcher: LauncherConfig {
                entries: vec![
                    LauncherEntry {
                        section_name: "launcher.Files".to_owned(),
                        label: "Files".to_owned(),
                        target: "explorer.exe".to_owned(),
                    },
                    LauncherEntry {
                        section_name: "launcher.Terminal".to_owned(),
                        label: "Windows Terminal".to_owned(),
                        target: "wt.exe".to_owned(),
                    },
                ],
            },
            ..ConfigFile::default()
        };
        assert_eq!(config, expected);
        assert!(diagnostics.is_empty(), "{diagnostics:?}");
    }

    #[test]
    fn invalid_bytes_in_a_header_comment_keep_the_section() {
        let (config, diagnostics) =
            read_config(b"[look] ; caf\xE9\nthickness = 72\n");
        assert_eq!(config.look.thickness_logical_pixels, Some(72.0));
        assert!(diagnostics.is_empty(), "{diagnostics:?}");
    }

    #[test]
    fn launcher_name_may_contain_a_close_bracket() {
        let (config, diagnostics) =
            read_config(b"[launcher.Tools [x86]] ; 32-bit\ntarget = tools.exe\n");
        assert_eq!(
            config.launcher.entries,
            vec![LauncherEntry {
                section_name: "launcher.Tools [x86]".to_owned(),
                label: "Tools [x86]".to_owned(),
                target: "tools.exe".to_owned(),
            }]
        );
        assert!(diagnostics.is_empty(), "{diagnostics:?}");
    }

    #[test]
    fn empty_launcher_suffix_takes_the_default_label() {
        let (config, _) = read_config(b"[launcher.]\ntarget = tools.exe\n");
        assert_eq!(
            config.launcher.entries,
            vec![LauncherEntry {
                section_name: "launcher.".to_owned(),
                label: LauncherEntry::DEFAULT_LABEL.to_owned(),
                target: "tools.exe".to_owned(),
            }]
        );
    }

    #[test]
    fn nul_byte_anywhere_refuses_the_whole_file() {
        // A NUL in UTF-8 text means BOM-less UTF-16 or not text at all, so even a
        // single one, deep in an otherwise valid file, refuses the file.
        let contents =
            "[look]\nthickness = 60\n[launcher.A]\nlabel = A\0\ntarget = a.exe\n";
        assert_eq!(
            parse_app_config(contents),
            Err(UndecodableFile::ContainsNul)
        );
    }

    #[test]
    fn lone_carriage_return_inside_a_value_splits_the_line() {
        // A lone CR ends a line, as Notepad shows it, so the text after it is a
        // line of its own and faults the section.
        let (config, diagnostics) = read_config(b"[launcher.A]\ntarget = a\rb.exe\n");
        assert_eq!(config.launcher, LauncherConfig::default());
        assert_eq!(diagnostics.len(), 1);
        assert_eq!(diagnostics[0].line_number, 3);
        assert!(matches!(
            diagnostics[0].kind,
            DiagnosticKind::MissingAssignment { .. }
        ));
    }

    #[test]
    fn dropped_section_before_the_base_equals_deleted_section() {
        let base: &[u8] = b"[look]\nthickness = 60\n[launcher.A]\ntarget = a.exe\n";
        let faulty_sections: [&[u8]; 7] = [
            b"[monitoring]\nsample_interval 500\n",
            b"[monitoring\nsample_interval = 500\n",
            b"[bra]\nthickness_logical_pixels = 80\n",
            b"[launcher.C]\nlabel = Caf\xE9\ntarget = c.exe\n",
            b"[launcher.Caf\xE9]\ntarget = c.exe\n",
            b"[launcher.C]\n= c.exe\n",
            b"[\\\\.\\DISPLAY2]\nedge = top\nenabled false\n",
        ];
        let (expected, _) = read_config(base);
        for faulty_section in faulty_sections {
            let (config, diagnostics) = read_config(&[faulty_section, base].concat());
            let shown = String::from_utf8_lossy(faulty_section);
            assert_eq!(config, expected, "{shown}");
            assert!(!diagnostics.is_empty(), "{shown}");
        }
    }

    #[test]
    fn broken_section_before_a_valid_copy_still_claims_the_name() {
        // The one place a dropped section is not a deleted one: the broken first
        // copy keeps its name, so the valid copy after it is a duplicate, and the
        // file loads as if both were deleted.
        let base: &[u8] = b"[look]\nthickness = 60\n[launcher.A]\ntarget = a.exe\n";
        let (config, diagnostics) = read_config(&[&b"[look]\nnonsense\n"[..], base].concat());
        let (expected, _) = read_config(b"[launcher.A]\ntarget = a.exe\n");
        assert_eq!(config, expected);
        let lines: Vec<usize> = diagnostics
            .iter()
            .map(|diagnostic| diagnostic.line_number)
            .collect();
        assert_eq!(lines, vec![2, 3]);
        assert!(matches!(
            diagnostics[1].kind,
            DiagnosticKind::DuplicateSection {
                first_line_number: 1,
                ..
            }
        ));
    }
}
