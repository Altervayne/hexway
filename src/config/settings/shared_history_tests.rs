//! One `[history]` section holding Hexway's shortcut and Hexsnap's
//! `keep_text`, as Hexway's own file reads and saves it: its shortcut reads,
//! the other file's key is reported once and left in place, and a change to
//! the shortcut neither drops, changes nor repeats it.

// -- Crate Imports --
use crate::config::decode::decode;
use crate::config::diagnostic::{Diagnostic, DiagnosticKind};
use crate::config::history_hotkey::{HistoryLayer, read_history_section};
use crate::config::ini::parse;
use crate::config::look::LayerSource;
use crate::config::start::HotkeySetting;
use crate::config::{Edit, store_from_text};

const BOTH: &str = "[history]\nhotkey = ctrl+shift+h\nkeep_text = true\n";

#[test]
fn hexway_s_reader_takes_its_shortcut_and_reports_hexsnap_s_key_once() {
    let mut diagnostics: Vec<Diagnostic> = Vec::new();
    let document = parse(&decode(BOTH.as_bytes()).unwrap(), &mut diagnostics);
    let mut layer = HistoryLayer::default();
    read_history_section(document.section("history").expect("the section"), LayerSource::SettingsFile, &mut layer, &mut diagnostics);
    assert!(matches!(layer.hotkey, Some(HotkeySetting::Chord(_))), "its own key reads: {layer:?}");
    let foreign: Vec<&str> = diagnostics
        .iter()
        .filter_map(|found| match &found.kind {
            DiagnosticKind::UnknownKey { key, .. } => Some(key.as_str()),
            _ => None,
        })
        .collect();
    assert_eq!(foreign, ["keep_text"], "{diagnostics:?}");
}

#[test]
fn a_change_to_hexway_s_shortcut_leaves_hexsnap_s_key_in_its_place_once() {
    let store = store_from_text(BOTH);
    let (saved, _) = store.with_operations(&[Edit::HistoryHotkey(HotkeySetting::Off).operation()]).expect("applied");
    let lines: Vec<String> = saved.editor().into_lines().into_iter().map(|line| line.text).collect();
    let text = lines.join("\n");
    assert_eq!(text.matches("[history]").count(), 1, "one section: {text}");
    assert!(text.contains("keep_text = true"), "the other file's key is not dropped or changed: {text}");
    assert_eq!(text.matches("keep_text").count(), 1, "nor repeated: {text}");
    assert!(text.contains("hotkey = none") && !text.contains("ctrl+shift+h"), "its own key changed: {text}");
}
