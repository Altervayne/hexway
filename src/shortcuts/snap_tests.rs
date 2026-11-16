//! Hexsnap's own entries in the tool tables: its keys and gestures are its
//! own, named for it and owned by it, shown by where its overlay stands and
//! never by a Hexspan mode; and every stage lists one way to leave, Esc.

// -- Crate Imports --
use super::def::Owner;
use super::{POINTER_KEYS, Scope, TOOL_KEYS, ToolScope};
use crate::screen_tools::SnapStage;

#[test]
fn hexsnaps_keys_and_gestures_are_its_own_shown_by_stage_and_never_by_mode() {
    let hexsnap = TOOL_KEYS.iter().filter(|def| def.scope == Scope::Tool(ToolScope::Snap));
    for def in hexsnap {
        assert!(def.id.starts_with("snap."), "{}", def.id);
        assert_eq!(def.owner, Owner::Hexsnap, "{}", def.id);
        assert!(def.hint.is_none_or(|hint| hint.modes.is_empty() && !hint.stages.is_empty()), "{}", def.id);
    }
    for key in POINTER_KEYS.iter() {
        let snap = key.scope == ToolScope::Snap;
        assert_eq!(snap, key.id.starts_with("snap."), "{}", key.id);
        assert!(key.hint.is_none_or(|hint| snap != hint.stages.is_empty()), "{}: stages are Hexsnap's alone", key.id);
    }
    let others = TOOL_KEYS.iter().filter(|def| def.scope != Scope::Tool(ToolScope::Snap));
    assert!(others.filter_map(|def| def.hint).all(|hint| hint.stages.is_empty()));
}

#[test]
fn every_stage_of_hexsnaps_overlay_lists_esc_and_one_main_gesture_or_key() {
    let stages = [
        SnapStage::AimWindow,
        SnapStage::AimElement,
        SnapStage::AimQuiet,
        SnapStage::Drawing,
        SnapStage::Anchored,
        SnapStage::WindowMode,
        SnapStage::ScreenMode,
        SnapStage::AllScreensMode,
        SnapStage::TextMode,
        SnapStage::HeldVideo,
        SnapStage::HeldPhoto,
        SnapStage::HeldText,
    ];
    let cancel = TOOL_KEYS.iter().find(|def| def.id == "snap.cancel").expect("Esc is listed");
    for stage in stages {
        assert!(cancel.hint.is_some_and(|hint| hint.stages.contains(&stage) && hint.priority == 0), "{stage:?}");
        let gestures = POINTER_KEYS.iter().filter(|key| key.hint.is_some_and(|hint| hint.stages.contains(&stage))).count();
        let shown = |def: &&super::ShortcutDef| def.id != cancel.id && def.hint.is_some_and(|hint| hint.stages.contains(&stage));
        let keys = TOOL_KEYS.iter().filter(shown).count();
        assert!(gestures + keys >= 1, "{stage:?} says what it does besides Esc");
    }
}
