//! The editor window: one at a time, holding one routine, quick command or
//! hive, opened by an explicit click on the screen it was asked from, with
//! its own button on the bar. Opening the record it holds brings it forward;
//! opening another swaps it in, leaving the one before as closing does (a
//! field's text applied, a step half made dropped), except while the Open
//! dialog its field asked for is up: then it only comes forward, so the pick
//! lands in the record it was made for. Closing never stops a run. A hive it
//! holds walks the bar's history with its Undo, as the bar's own Undo does;
//! a routine or command walks the settings history.

// -- Crate Imports --
use super::super::AppState;
use super::super::settings_lifecycle::{SettingsOpening, bring_forward};
use super::super::settings_window::Pane;
use super::super::start_close::StartClose;
use crate::ui::{RecordOpen, RecordRequest};

/// What asking for a record does with the editor window.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(in crate::app::state) enum RecordOpening {
    /// No window yet: one opens.
    Create,
    /// The window comes forward as it is.
    Forward,
    /// The window takes the record asked for.
    Swap,
}

/// What asking for `request` does: `held` is what the open window holds
/// (`None` when no window is open), `dialog_up` whether the Open dialog its
/// field asked for is up over it.
pub(in crate::app::state) fn record_opening(
    held: Option<Option<&RecordOpen>>,
    request: &RecordRequest,
    dialog_up: bool,
) -> RecordOpening {
    let Some(held) = held else {
        return RecordOpening::Create;
    };
    let same = held == Some(&request.open)
        && !request.open.is_new()
        && request.step.is_none()
        && request.rename_member.is_none();
    if same || dialog_up {
        return RecordOpening::Forward;
    }
    RecordOpening::Swap
}

impl AppState {
    /// Open the editor window on what `request` names, on the screen
    /// `opening` names; bring it forward when it holds that already, or
    /// while its Open dialog is up.
    pub(in crate::app::state) fn open_record_window(&mut self, request: RecordRequest, opening: SettingsOpening) {
        let opening = self.asked_from(opening);
        self.close_start(StartClose::HandOver);
        self.drop_hover_card();
        let held = self.settings_app.record.as_ref().map(|instance| instance.view.record_open());
        match record_opening(held, &request, self.dialog_owned_by(Pane::Record)) {
            RecordOpening::Forward => {
                if let Some(instance) = &self.settings_app.record {
                    bring_forward(instance.handle);
                }
                return;
            }
            RecordOpening::Swap => {
                self.leave_record_window();
                if let Some(instance) = self.settings_app.record.as_mut() {
                    instance.view.show_record(request, false);
                    bring_forward(instance.handle);
                }
                self.settings_app.acting = Pane::Record;
                self.refresh_settings_window();
                self.refresh_window_lists();
                return;
            }
            RecordOpening::Create => {}
        }
        let first_open = !self.settings_app.editor_seen;
        let Some(instance) = self.create_pane(opening, Some((request, first_open))) else {
            return;
        };
        self.settings_app.editor_seen = true;
        self.settings_app.record_title = instance.view.window_title();
        self.settings_app.record = Some(instance);
        self.settings_app.acting = Pane::Record;
        self.refresh_settings_window();
        self.show_pane(Pane::Record);
    }

    /// Whether the Open dialog is up over `pane`'s window: the editor window
    /// owns the one its fields ask for, and every other is the settings
    /// window's to wait for.
    pub(in crate::app::state) fn dialog_owned_by(&self, pane: Pane) -> bool {
        self.runs.dialog_open.get() && self.settings_app.editor_dialog == (pane == Pane::Record)
    }

    /// Close the editor window: Done, Close, its caption, Ctrl+W or Alt+F4.
    pub(in crate::app::state) fn close_record_window(&mut self) {
        // Dropping the Open dialog's owner would strand the dialog.
        if self.dialog_owned_by(Pane::Record) || self.settings_app.record.is_none() {
            return;
        }
        self.leave_record_window();
        if let Some(instance) = &self.settings_app.record {
            instance.handle.place_system_caret(None);
        }
        self.settings_app.record = None;
        self.settings_app.acting = Pane::Settings;
        self.refresh_window_lists();
    }

    /// What leaving the record held does: what its field holds applied, a
    /// shortcut being recorded stopped.
    pub(in crate::app::state) fn leave_record_window(&mut self) {
        self.settings_app.acting = Pane::Record;
        let Some(instance) = self.settings_app.record.as_mut() else {
            return;
        };
        let recording = instance.view.capturing();
        let typed = instance.view.apply_typing();
        if let Some(outcome) = typed {
            self.act_on_settings_outcome(outcome);
        }
        if recording {
            self.stop_shortcut_capture();
        }
    }

    /// Whether the editor window, acting now, holds a hive.
    pub(in crate::app::state) fn acting_on_hive(&self) -> bool {
        self.settings_app.acting == Pane::Record
            && self
                .settings_app
                .record
                .as_ref()
                .is_some_and(|instance| matches!(instance.view.record_open(), Some(RecordOpen::Hive(_))))
    }

    /// Ctrl+Z in the editor window holding a hive: the bar's newest step.
    pub(in crate::app::state) fn undo_hive_edit(&mut self) {
        if let Some(serial) = self.windows.bar_history.newest_serial() {
            self.walk_bar_history(serial);
            self.refresh_settings_window();
        }
    }

    /// Keep the editor window's rows on the run of the routine it holds,
    /// drawing again only when that run changed; another routine's run is
    /// not its.
    pub(in crate::app::state) fn follow_record_run(&mut self) {
        let Some(instance) = self.settings_app.record.as_ref() else {
            return;
        };
        let held = match instance.view.record_open() {
            Some(RecordOpen::Record(section)) => section.as_str(),
            _ => return,
        };
        let ours = |run: Option<&crate::ui::EditorRun>| run.filter(|run| run.routine == held).cloned();
        let run = self.runs.runner.editor_run(self.catalog());
        if ours(instance.view.editor_run()) != ours(run.as_ref()) {
            self.refresh_settings_window();
        }
    }

    /// The editor window's title, as Windows lists it and its button says
    /// it, in the language shown now and for the record's name now; its
    /// button follows a change.
    pub(in crate::app::state) fn retitle_record_window(&mut self) {
        let Some(instance) = &self.settings_app.record else {
            return;
        };
        let title = instance.view.window_title();
        if title == self.settings_app.record_title {
            return;
        }
        instance.handle.set_title(&title);
        self.settings_app.record_title = title;
        self.refresh_window_lists();
    }
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::{RecordOpening, record_opening};
    use crate::ui::{RecordOpen, RecordRequest};

    #[test]
    fn a_record_swaps_in_unless_it_is_held_or_the_open_dialog_waits_on_the_window() {
        let morning = RecordOpen::Record("routine.r1".to_owned());
        let evening = RecordRequest::of(RecordOpen::Record("routine.r2".to_owned()));
        assert_eq!(record_opening(None, &evening, false), RecordOpening::Create);
        assert_eq!(record_opening(None, &evening, true), RecordOpening::Create, "no window, no dialog of its own");
        assert_eq!(record_opening(Some(Some(&morning)), &evening, false), RecordOpening::Swap);
        assert_eq!(
            record_opening(Some(Some(&morning)), &evening, true),
            RecordOpening::Forward,
            "the pick lands in the record it was made for"
        );
        let same = RecordRequest::of(morning.clone());
        assert_eq!(record_opening(Some(Some(&morning)), &same, false), RecordOpening::Forward);
        let on_step = RecordRequest {
            step: Some(1),
            ..RecordRequest::of(morning.clone())
        };
        assert_eq!(record_opening(Some(Some(&morning)), &on_step, false), RecordOpening::Swap, "opens on its step");
        let new = RecordRequest::of(RecordOpen::NewRoutine);
        assert_eq!(record_opening(Some(Some(&RecordOpen::NewRoutine)), &new, false), RecordOpening::Swap);
    }
}
