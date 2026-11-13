//! Each birth point read from its source: between the moment the thing to
//! note is in hand and its note, there is no `return` and no `?`, so no
//! early exit (no chip screen, a delay holding the chip, Hexway quitting,
//! the person away, a recovery with no screen) can lose the entry. And no
//! entry is noted twice: a held end said later, the newest recovered file
//! named on the chip, text copied again from the chip, a still saved again
//! into a chosen folder.

/// The source of `name`'s body in `source`: from its signature to the
/// first line that closes it at the method's indent.
fn body<'a>(source: &'a str, name: &str) -> &'a str {
    let start = source.find(&format!("fn {name}(")).unwrap_or_else(|| panic!("{name} is defined"));
    let end = source[start..].find("\n    }\n").map_or(source.len(), |end| start + end);
    &source[start..end]
}

/// The source from `taken` to `noted` in `source`, both there in that order.
fn between<'a>(source: &'a str, taken: &str, noted: &str) -> &'a str {
    let start = source.find(taken).unwrap_or_else(|| panic!("{taken} is there"));
    let end = source[start..].find(noted).unwrap_or_else(|| panic!("{noted} follows {taken}")) + start;
    &source[start..end]
}

/// Assert that nothing between `taken` and `noted` in `source` leaves early.
fn noted_before_any_exit(part: &str, source: &str, taken: &str, noted: &str) {
    let slice = between(source, taken, noted);
    assert!(!slice.contains("return") && !slice.contains('?'), "{part}: an exit before the note:\n{slice}");
}

#[test]
fn every_birth_point_notes_before_anything_can_leave_early() {
    let capture = include_str!("../screen_tool/snap_capture.rs");
    let finished = body(capture, "show_finished_capture");
    noted_before_any_exit("a still", finished, "pending.outcome.copied =", "self.note_finished_capture(&mut pending);");
    let drained = body(capture, "drain_snap_outputs");
    noted_before_any_exit("a replaced still", drained, "pending.serial == outcome.serial) else {", "self.note_late_answer(");
    let history = include_str!("../screen_tool/snap_history.rs");
    let replacing = body(history, "await_capture");
    noted_before_any_exit("a still replaced", replacing, "if let Some(note) = replaced.history", "self.keep_replaced_capture(");
    let text = body(include_str!("../screen_tool/snap_text.rs"), "on_recognized");
    noted_before_any_exit("text read", text, "let step = text_step(", "self.note_text_read(");
    let lifecycle = include_str!("../screen_tool/recording/lifecycle.rs");
    noted_before_any_exit("a recording's end", body(lifecycle, "say_recording_end"), "fn say_recording_end(", "self.note_recording_end(");
    let recovery = body(include_str!("../screen_tool/recording/recovery_worker.rs"), "drain_recovery");
    noted_before_any_exit("recovered files", recovery, "self.screen_tool.lifecycle.recovery = None;", "self.note_recovered(");
    let measure = body(include_str!("../screen_tool/span_copy.rs"), "copy_measurement");
    noted_before_any_exit("a measure", measure, "fn copy_measurement(", "self.note_measure(");
}

#[test]
fn every_still_awaited_goes_through_the_one_place_that_keeps_a_replaced_one() {
    let capture = include_str!("../screen_tool/snap_capture.rs");
    assert!(!capture.contains("snap_pending = Some("), "no still replaced without its note kept");
    for method in ["begin_capture", "save_capture_into"] {
        assert!(body(capture, method).contains("self.await_capture(pending);"), "{method}");
    }
    assert!(body(capture, "save_capture_into").contains("history: kept.history,"), "a save elsewhere updates the same entry");
}

#[test]
fn nothing_is_noted_twice() {
    let text = include_str!("../screen_tool/snap_text.rs");
    for again in ["drain_text_copy", "copy_kept_text", "show_text_chip"] {
        assert!(!body(text, again).contains("note_"), "{again} notes nothing: the read was noted");
    }
    let lifecycle = include_str!("../screen_tool/recording/lifecycle.rs");
    let inner = body(lifecycle, "say_or_hold_recording_end");
    assert!(inner.contains("quitting()") && !inner.contains("note_"));
    let held = body(lifecycle, "say_held_recording_end");
    assert!(held.contains("self.say_or_hold_recording_end(") && !held.contains("self.say_recording_end("), "noted when it came");
    let recovery = body(include_str!("../screen_tool/recording/recovery_worker.rs"), "drain_recovery");
    assert!(recovery.contains("self.say_or_hold_recording_end(") && !recovery.contains("self.say_recording_end("));
}

#[test]
fn colours_stay_with_hexpick_s_own_writer() {
    let picks = include_str!("../screen_tool/pick_input.rs");
    assert!(!picks.contains("note_history") && picks.contains("HistoryWriter::spawn("));
}
