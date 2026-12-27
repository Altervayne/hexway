//! The answer about recording is no step Undo walks: taking it back would
//! record without a question.

// -- Crate Imports --
use super::*;

#[test]
fn an_answer_about_recording_is_no_step_to_walk() {
    let scratch = ScratchDirectory::new("side_commit_answer");
    let (hexpick, hexspan) = (paths(&scratch, "Hexpick"), paths(&scratch, "Hexspan"));
    let mut app = sides(&scratch, &hexpick, &hexspan);
    let answer = |yes: &str| vec![HexboardKey::Capture.operation(yes), HexboardKey::Answered.operation("true")];
    for yes in ["true", "false"] {
        let parts = commit(&mut app, answer(yes));
        assert!(matches!(&parts[..], [SidePart { file: SettingsFile::Hexboard, recorded: None, refused: None, .. }]), "{parts:?}");
        assert_eq!(app.hexboard.board_settings().says_yes(), yes == "true");
    }
    assert_eq!(app.hexpick.order.next_trimmed(true, &held_of(&app)), None, "nothing to undo");
    let mut mixed = answer("true");
    mixed.push(HexboardKey::MaxItems.operation("50"));
    commit(&mut app, mixed);
    let step = app.hexboard.history.take_undo().expect("the rest is one");
    assert_eq!(step.changes.len(), 1, "{:?}", step.changes);
    app.hexboard.writer = None;
}
