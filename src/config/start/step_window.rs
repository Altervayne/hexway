//! A step's window keys, read once: whether it waits for a window, what it
//! does when one is already open, which window is its own, and where that
//! window goes. A bad placement value is reported and falls back; a matcher
//! clause that cannot be read drops the step's whole matcher, never reads as
//! "any", since fewer clauses would match more windows. With `if_open` not
//! written, a step that runs an app or a program with no arguments uses the
//! window already open, and one with arguments opens another. These keys
//! decide where a window goes and which one, never what runs.

// -- Crate Imports --
use super::StartRecordSink;
use super::placement::{
    Frame, ScreenChoice, WindowState, ZonePlace, parse_rect, parse_screen, parse_state, parse_zone,
};
use super::problem::StartProblem;
use super::runnable::Runnable;
use super::window_matcher::{
    IfOpen, WindowMatcher, parse_if_open, parse_process_name, parse_title_rule,
};
use crate::config::ini::IniSection;
use crate::config::values::{non_empty_value, read_value};

/// The keys that place a window.
const PLACE_KEYS: [&str; 4] = ["screen", "zone", "rect", "state"];
/// The keys that say which window is the step's.
pub(in crate::config) const MATCH_KEYS: [&str; 7] = [
    "match_aumid",
    "match_process",
    "match_process_path",
    "match_class",
    "match_explorer_folder",
    "title_rule",
    "title",
];

/// What a dropped matcher leaves.
const NO_MATCHER: &str = "no matcher: the step neither waits for nor places a window";

// ##########
// # Values #
// ##########

/// Where a step's window goes.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct WindowPlace {
    pub screen: ScreenChoice,
    /// `None`: the app decides the frame; only the screen and state apply.
    pub frame: Option<Frame>,
    pub state: WindowState,
}

/// A step's window keys as written.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct WindowKeys {
    /// `wait` when written: `Some(true)` for `window`.
    pub wait: Option<bool>,
    /// `if_open` when written.
    pub if_open: Option<IfOpen>,
    pub place: Option<WindowPlace>,
    /// `None` when a clause could not be read: the step has no matcher.
    pub matcher: Option<WindowMatcher>,
}

impl Default for WindowKeys {
    fn default() -> WindowKeys {
        WindowKeys {
            wait: None,
            if_open: None,
            place: None,
            matcher: Some(WindowMatcher::default()),
        }
    }
}

/// The window a step waits for and places, once what it runs is known.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct StepWindow {
    pub if_open: IfOpen,
    /// The written clauses; the app adds the identity the target gives when
    /// none is written.
    pub matcher: WindowMatcher,
    pub place: Option<WindowPlace>,
}

impl WindowKeys {
    /// The window of a step running `run` (none for a wait): `None` when it
    /// waits for no window, or its matcher was dropped.
    pub fn window(&self, run: Option<&Runnable>) -> Option<StepWindow> {
        let matcher = self.matcher.clone()?;
        let opens_window = run.is_some_and(Runnable::opens_window);
        let waits_by_default = run.is_some_and(Runnable::waits_for_window_by_default);
        let waits = self
            .wait
            .unwrap_or(waits_by_default || (opens_window && self.place.is_some()));
        waits.then(|| StepWindow {
            if_open: self.if_open.unwrap_or_else(|| default_if_open(run)),
            matcher,
            place: self.place.clone(),
        })
    }
}

/// What a step does with a window already open when `if_open` is not
/// written: with no arguments it uses that window, with arguments it opens
/// another.
fn default_if_open(run: Option<&Runnable>) -> IfOpen {
    if run.is_some_and(Runnable::has_arguments) {
        IfOpen::Another
    } else {
        IfOpen::Use
    }
}

// ###########
// # Reading #
// ###########

/// Read a step's window keys, reporting each that cannot be read.
pub(super) fn read_window_keys(section: &IniSection, sink: &mut StartRecordSink<'_>) -> WindowKeys {
    let diagnostics = &mut *sink.diagnostics;
    let wait = read_value(
        section,
        "wait",
        |value| match value.to_ascii_lowercase().as_str() {
            "window" => Ok(true),
            "none" => Ok(false),
            _ => Err("none or window"),
        },
        "the kind's default",
        diagnostics,
    )
    .map(|(wait, _)| wait);
    let if_open = read_value(
        section,
        "if_open",
        parse_if_open,
        "the default (use with no arguments, another with them)",
        diagnostics,
    )
    .map(|(value, _)| value);
    let place = read_place(section, sink);
    let matcher = read_matcher(section, NO_MATCHER, sink);
    if wait == Some(false) {
        for key in PLACE_KEYS.iter().chain(MATCH_KEYS.iter()) {
            ignore_key(section, key, "the step sets wait = none", sink);
        }
    }
    WindowKeys {
        wait,
        if_open,
        place,
        matcher,
    }
}

/// Report `key` as ignored, when the section sets it.
pub(super) fn ignore_key(
    section: &IniSection,
    key: &str,
    why: &'static str,
    sink: &mut StartRecordSink<'_>,
) {
    if let Some(entry) = section.entry(key).filter(|entry| !entry.value.is_empty()) {
        sink.problem_at(
            entry.line_number,
            &section.name,
            StartProblem::StepKeyIgnored {
                key: entry.key.clone(),
                why,
            },
        );
    }
}

/// The step's placement: a bad zone or rect drops it; a bad screen falls back
/// to the main screen and a bad state to normal.
fn read_place(section: &IniSection, sink: &mut StartRecordSink<'_>) -> Option<WindowPlace> {
    let diagnostics = &mut *sink.diagnostics;
    let written = |key: &str| non_empty_value(section, key).is_some();
    if !PLACE_KEYS.iter().any(|key| written(key)) {
        return None;
    }
    let screen = read_value(section, "screen", parse_screen, "main", diagnostics)
        .map_or(ScreenChoice::Main, |(screen, _)| screen);
    let state =
        read_value(section, "state", parse_state, "normal", diagnostics).map(|(state, _)| state);
    let zone = read_value(section, "zone", parse_zone, "no placement", diagnostics);
    let rect = read_value(section, "rect", parse_rect, "no placement", diagnostics);
    if (written("zone") && zone.is_none()) || (written("rect") && rect.is_none()) {
        return None;
    }
    let zone = zone.map(|(zone, _)| zone);
    let frame = match (rect, zone) {
        (Some((rect, _)), _) | (None, Some(ZonePlace::Rect(rect))) => Some(Frame::Rect(rect)),
        (None, Some(ZonePlace::Centered)) => Some(Frame::Centered),
        (None, Some(ZonePlace::Maximized) | None) => None,
    };
    let state = state.unwrap_or(if zone == Some(ZonePlace::Maximized) {
        WindowState::Maximized
    } else {
        WindowState::Normal
    });
    Some(WindowPlace {
        screen,
        frame,
        state,
    })
}

/// The written clauses, or `None` when one cannot be read.
pub(in crate::config) fn read_matcher(
    section: &IniSection,
    dropped: &'static str,
    sink: &mut StartRecordSink<'_>,
) -> Option<WindowMatcher> {
    let diagnostics = &mut *sink.diagnostics;
    let mut readable = true;
    let mut text = |key: &str, parse: fn(&str) -> Result<String, &'static str>| {
        let written = non_empty_value(section, key).is_some();
        let value = read_value(section, key, parse, dropped, diagnostics);
        readable &= !written || value.is_some();
        value.map(|(value, _)| value)
    };
    let any_text = |value: &str| Ok(value.to_owned());
    let mut matcher = WindowMatcher {
        app_user_model_id: text("match_aumid", any_text),
        process: text("match_process", parse_process_name),
        process_path: text("match_process_path", any_text),
        class: text("match_class", any_text),
        explorer_folder: text("match_explorer_folder", any_text),
        title: None,
    };
    let title = non_empty_value(section, "title");
    if non_empty_value(section, "title_rule").is_some() {
        let rule = read_value(
            section,
            "title_rule",
            |rule| parse_title_rule(rule, title.as_deref()),
            dropped,
            diagnostics,
        );
        readable &= rule.is_some();
        matcher.title = rule.map(|(rule, _)| rule);
    } else if title.is_some() {
        ignore_key(section, "title", "it needs a title_rule", sink);
    }
    readable.then_some(matcher)
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::{WindowKeys, WindowPlace, read_window_keys};
    use crate::config::decode::decode;
    use crate::config::ini::parse;
    use crate::config::start::StartRecordSink;
    use crate::config::start::placement::{Frame, PlacementRect, ScreenChoice, WindowState};
    use crate::config::start::window_matcher::{IfOpen, TitleRule};
    use crate::config::{RunWindow, Runnable, TileTarget};

    /// A program run in sight, with `arguments`.
    fn run(arguments: &[&str]) -> Runnable {
        Runnable::Run {
            program: "code.exe".to_owned(),
            arguments: arguments
                .iter()
                .map(|argument| (*argument).to_owned())
                .collect(),
            folder: None,
            window: RunWindow::Normal,
            elevated: false,
        }
    }

    /// A link: it can open a window, and waits for none unless placed.
    fn link() -> Runnable {
        Runnable::Open {
            target: TileTarget::Url("https://example.com".to_owned()),
            arguments: Vec::new(),
        }
    }

    fn keys(text: &str) -> (WindowKeys, usize) {
        let decoded = decode(format!("[routine_step.r.a]\n{text}").as_bytes()).expect("decodes");
        let document = parse(&decoded, &mut Vec::new());
        let mut diagnostics = Vec::new();
        let mut sink = StartRecordSink {
            diagnostics: &mut diagnostics,
        };
        let keys = read_window_keys(&document.sections()[0], &mut sink);
        (keys, diagnostics.len())
    }

    #[test]
    fn rect_wins_over_zone_and_a_maximized_zone_maximizes() {
        let (read, reports) = keys("zone = left_half\nrect = 0.25, 0, 0.5, 1\n");
        assert_eq!(reports, 0);
        let place = read.place.expect("placed");
        assert_eq!(
            place.frame,
            Some(Frame::Rect(PlacementRect {
                left: 2500,
                top: 0,
                width: 5000,
                height: 10000
            }))
        );
        let (read, _) = keys("zone = maximized\nscreen = right\n");
        let place = read.place.expect("placed");
        assert_eq!(place.state, WindowState::Maximized);
        assert_eq!(place.frame, None);
    }

    #[test]
    fn a_bad_zone_drops_the_placement_and_a_bad_screen_falls_back_to_main() {
        let (read, reports) = keys("zone = wherever\nscreen = main\n");
        assert_eq!((read.place, reports), (None, 1));
        let (read, reports) = keys("zone = left_half\nscreen = west\n");
        assert_eq!(reports, 1);
        assert_eq!(
            read.place.map(|place| place.screen),
            Some(ScreenChoice::Main)
        );
    }

    #[test]
    fn an_unreadable_clause_drops_the_matcher_never_broadening_it() {
        let (read, reports) = keys("match_process = C:\\Tools\\code.exe\n");
        assert_eq!((read.matcher.clone(), reports), (None, 1));
        assert!(
            read.window(Some(&run(&[]))).is_none(),
            "no wait, no placement"
        );
        let (read, reports) = keys("title_rule = sometimes\ntitle = Notes\n");
        assert_eq!((read.matcher, reports), (None, 1));
        let (read, reports) = keys("title_rule = contains\n");
        assert_eq!((read.matcher, reports), (None, 1), "the title is missing");
        let (read, _) =
            keys("title_rule = starts_with\ntitle = Notes\nmatch_process = notepad.exe\n");
        let matcher = read.matcher.expect("readable");
        assert_eq!(
            matcher.title,
            Some(TitleRule::StartsWith("Notes".to_owned()))
        );
        assert_eq!(matcher.process.as_deref(), Some("notepad.exe"));
    }

    #[test]
    fn placement_keys_with_wait_none_are_ignored_and_reported() {
        let (read, reports) = keys("wait = none\nzone = left_half\nmatch_process = a.exe\n");
        assert_eq!(reports, 2);
        assert!(read.window(Some(&run(&[]))).is_none());
    }

    #[test]
    fn a_placement_makes_a_window_step_wait_by_default() {
        let (read, _) = keys("zone = right_half\nif_open = skip\n");
        let window = read.window(Some(&link())).expect("waits");
        assert_eq!(window.if_open, IfOpen::Skip);
        assert_eq!(
            window.place,
            Some(WindowPlace {
                screen: ScreenChoice::Main,
                frame: Some(Frame::Rect(PlacementRect {
                    left: 5000,
                    top: 0,
                    width: 5000,
                    height: 10000
                })),
                state: WindowState::Normal,
            })
        );
        assert!(
            read.window(Some(&Runnable::Action("lock".to_owned())))
                .is_none(),
            "nothing opens a window"
        );
        let (plain, _) = keys("");
        assert!(plain.window(Some(&link())).is_none());
        assert!(plain.window(Some(&run(&[]))).is_some());
    }

    #[test]
    fn an_open_app_is_used_with_no_arguments_and_another_opens_with_them() {
        let (plain, _) = keys("");
        let used = plain.window(Some(&run(&[]))).expect("waits");
        assert_eq!(used.if_open, IfOpen::Use);
        let another = plain.window(Some(&run(&["--new"]))).expect("waits");
        assert_eq!(another.if_open, IfOpen::Another);
        let (written, _) = keys("if_open = another\n");
        assert_eq!(
            written.window(Some(&run(&[]))).map(|w| w.if_open),
            Some(IfOpen::Another)
        );
        let (skips, _) = keys("if_open = skip\n");
        assert_eq!(
            skips.window(Some(&run(&["--new"]))).map(|w| w.if_open),
            Some(IfOpen::Skip)
        );
        let (used_anyway, _) = keys("if_open = use\n");
        assert_eq!(
            used_anyway
                .window(Some(&run(&["--new"])))
                .map(|w| w.if_open),
            Some(IfOpen::Use)
        );
    }
}
