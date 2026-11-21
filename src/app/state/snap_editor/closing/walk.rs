//! The walk a quit the person asked for takes through the open editors,
//! read from where each stands: an output under way ends first, then each
//! edited editor asks in turn, and Cancel on the one asking stops the quit.

// -- Crate Imports --
use crate::platform::WindowHandle;

/// Where a quit waits on the editors.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(in crate::app::state::snap_editor) enum QuitWalk {
    /// An output under way ends first.
    Outputs,
    /// The editor on this window asks before it closes.
    Asking(WindowHandle),
}

/// One open editor, as the walk reads it.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) struct Standing {
    pub(super) window: WindowHandle,
    /// It holds edits, and was not discarded.
    pub(super) edited: bool,
    /// An output is under way.
    pub(super) busy: bool,
    /// Its band shows.
    pub(super) asking: bool,
}

/// What a quit does next.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum WalkStep {
    /// Nothing holds it: it goes on, from the start of the walk.
    Go,
    Wait(QuitWalk),
    /// This editor asks next.
    Ask(WindowHandle),
    /// The person kept an editor open: the quit stops.
    Cancel,
}

/// Where a quit starts with `editors` open: outputs end first, then the
/// oldest edited editor asks.
pub(super) fn walk_from(editors: &[Standing]) -> WalkStep {
    if editors.iter().any(|editor| editor.busy) {
        return WalkStep::Wait(QuitWalk::Outputs);
    }
    editors.iter().find(|editor| editor.edited).map_or(WalkStep::Go, |editor| WalkStep::Ask(editor.window))
}

/// Where a quit waiting at `walk` stands now, with `editors` open: the
/// editor asked kept open, with its edits and no band, cancels it.
pub(super) fn walk_on(walk: QuitWalk, editors: &[Standing]) -> WalkStep {
    let asked = match walk {
        QuitWalk::Outputs => None,
        QuitWalk::Asking(window) => editors.iter().find(|editor| editor.window == window),
    };
    match (walk, asked) {
        (QuitWalk::Outputs, _) if editors.iter().any(|editor| editor.busy) => WalkStep::Wait(walk),
        (QuitWalk::Asking(_), Some(editor)) if editor.asking || editor.busy => WalkStep::Wait(walk),
        (QuitWalk::Asking(_), Some(editor)) if editor.edited => WalkStep::Cancel,
        _ => WalkStep::Go,
    }
}

/// Whether Cancel on the editor `window` stops the quit at `walk`: only
/// when that editor is the one asking for it.
pub(super) fn cancels_walk(walk: Option<QuitWalk>, window: WindowHandle) -> bool {
    walk == Some(QuitWalk::Asking(window))
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::{QuitWalk, Standing, WalkStep, cancels_walk, walk_from, walk_on};
    use crate::platform::WindowHandle;

    fn editor(raw: isize, edited: bool) -> Standing {
        Standing { window: WindowHandle::for_test(raw), edited, busy: false, asking: false }
    }

    #[test]
    fn a_quit_asks_of_each_edited_editor_in_turn_and_cancel_on_any_stops_it() {
        let (first, second, clean) = (editor(1, true), editor(2, true), editor(3, false));
        assert!(walk_from(&[clean]) == WalkStep::Go, "nothing edited: the quit goes on");
        assert!(walk_from(&[clean, first, second]) == WalkStep::Ask(first.window), "the oldest edited one asks");
        let asking = QuitWalk::Asking(first.window);
        let shown = Standing { asking: true, ..first };
        assert!(walk_on(asking, &[shown, second]) == WalkStep::Wait(asking), "its band shows");
        let saving = Standing { busy: true, ..first };
        assert!(walk_on(asking, &[saving, second]) == WalkStep::Wait(asking), "Save runs");
        assert!(walk_on(asking, &[second]) == WalkStep::Go, "it closed: the next one");
        assert!(walk_from(&[second]) == WalkStep::Ask(second.window), "then the next one asks");
        assert!(walk_on(QuitWalk::Asking(second.window), &[second]) == WalkStep::Cancel, "kept open with its edits");
        let done_with_nothing = Standing { edited: false, ..first };
        assert!(walk_on(asking, &[done_with_nothing]) == WalkStep::Go, "nothing left to ask of it");
    }

    #[test]
    fn cancel_stops_the_quit_only_on_the_editor_it_is_asking_of() {
        let (asked, other) = (WindowHandle::for_test(1), WindowHandle::for_test(2));
        assert!(cancels_walk(Some(QuitWalk::Asking(asked)), asked));
        assert!(!cancels_walk(Some(QuitWalk::Asking(asked)), other), "another editor's own close band");
        assert!(!cancels_walk(Some(QuitWalk::Outputs), asked));
        assert!(!cancels_walk(None, asked), "no quit under way");
    }

    #[test]
    fn an_output_under_way_ends_before_any_editor_asks() {
        let busy = Standing { busy: true, ..editor(4, false) };
        let edited = editor(5, true);
        assert!(walk_from(&[edited, busy]) == WalkStep::Wait(QuitWalk::Outputs), "the output first");
        assert!(walk_on(QuitWalk::Outputs, &[edited, busy]) == WalkStep::Wait(QuitWalk::Outputs), "still under way");
        assert!(walk_on(QuitWalk::Outputs, &[edited]) == WalkStep::Go, "ended: the walk starts over");
    }
}
