//! A quit Setup or the uninstaller asked for, met by the open editors: one
//! holding edits not saved, or exporting a recording, keeps the program
//! running. Its editor comes forward and asks what a close asks, about that
//! editor alone: the answer never quits the program, Setup asks again. An
//! editor whose output is under way is left to end it.

// -- Crate Imports --
use super::super::super::AppState;
use super::super::SnapEditors;
use super::walk::Standing;
use super::{EditorInstance, loses_on_quit};
use crate::platform::WindowHandle;

/// What holds a quit Setup asked for.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Held {
    /// This editor asks; whether its question shows already.
    Asks(WindowHandle, bool),
    /// Every editor that would lose something is writing it.
    Writes,
}

/// What of `editors` holds a quit Setup asked for, if anything: a question
/// that shows already, else the oldest editor that can ask, else the outputs
/// that write what it would lose.
fn held_by(editors: &[Standing]) -> Option<Held> {
    let losing = || editors.iter().filter(|editor| loses_on_quit(editor.edited, editor.exporting));
    let asking = losing().find(|editor| editor.asking).map(|editor| Held::Asks(editor.window, true));
    let next = || losing().find(|editor| !editor.busy || editor.exporting).map(|editor| Held::Asks(editor.window, false));
    asking.or_else(next).or_else(|| losing().next().map(|_| Held::Writes))
}

impl SnapEditors {
    /// Whether an open editor exports a recording.
    pub(in crate::app::state) fn holds_export(&self) -> bool {
        self.open.iter().any(EditorInstance::exports)
    }
}

impl AppState {
    /// Whether the editors keep the program running although Setup or the
    /// uninstaller asked it to quit; the one that asks comes forward. An open
    /// text box is committed first, so its text counts, and the marks on the
    /// host say at once what Setup waits for, or that nothing does.
    pub(in crate::app::state) fn editors_hold_setup(&mut self) -> bool {
        self.settle_idle_editors();
        let held = held_by(&self.snap_editors.standing());
        match held {
            Some(Held::Asks(window, true)) => self.bring_editor_forward(window),
            Some(Held::Asks(window, false)) => self.close_snap_editor(window),
            Some(Held::Writes) | None => {}
        }
        self.mark_busy_for_setup();
        held.is_some()
    }
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::{Held, Standing, held_by};
    use crate::platform::WindowHandle;

    fn editor(raw: isize) -> Standing {
        Standing { window: WindowHandle::for_test(raw), edited: false, busy: false, exporting: false, asking: false }
    }

    #[test]
    fn a_setup_s_quit_is_held_by_an_edit_not_saved_or_an_export_and_by_nothing_else() {
        let (clean, edited) = (editor(1), Standing { edited: true, ..editor(2) });
        assert!(held_by(&[]).is_none() && held_by(&[clean]).is_none(), "nothing to lose");
        assert!(held_by(&[Standing { busy: true, ..clean }]).is_none(), "the quit itself waits for a copy on its way");
        assert!(held_by(&[clean, edited]) == Some(Held::Asks(edited.window, false)), "the edit is never dropped");
        let exporting = Standing { exporting: true, ..editor(3) };
        assert!(held_by(&[exporting]) == Some(Held::Asks(exporting.window, false)));
        let saving = Standing { busy: true, ..edited };
        assert!(held_by(&[saving]) == Some(Held::Writes), "its save is not in the file yet");
        assert!(held_by(&[saving, exporting]) == Some(Held::Asks(exporting.window, false)));
        let asking = Standing { edited: true, asking: true, ..editor(4) };
        assert!(held_by(&[edited, asking]) == Some(Held::Asks(asking.window, true)), "one question at a time");
    }

    #[test]
    fn hexway_and_a_module_s_program_both_stay_before_anything_of_the_quit_runs() {
        let quit = include_str!("../../quit.rs").replace("\r\n", "\n");
        for name in ["fn quit_for_setup(&mut self) {", "fn quit_module_for_setup(&mut self) {"] {
            let body = quit.split_once(name).expect("defined").1.split_once("\n    }\n").expect("closed").0;
            assert!(body.trim_start().starts_with("if self.editors_hold_setup() {\n            return;"), "{name} {body}");
        }
    }
}
