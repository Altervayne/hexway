//! "New routine" and "New quick command", from Start's edit mode or the
//! Routines page: the editor window opens on one not written yet, which is
//! written, its tile with it on the page "+ Add" was used on (or its item at
//! the side panel's end, from the panel's "+ Add"), on its first
//! real change: a routine's name entered or its first step, a quick
//! command's first field made whole. A routine written with its first step
//! is two steps of the history, so Undo takes the step back, then the
//! routine, and the window holds it unwritten again.

// -- Crate Imports --
use super::super::AppState;
use super::super::settings_lifecycle::SettingsOpening;
use super::record_commits::MadeFor;
use crate::config::RecordEdit;
use crate::ui::copy::Phrase;
use crate::ui::settings_copy as copy;
use crate::ui::{Creation, RecordOpen, RecordRequest};

impl AppState {
    /// Open the editor window on what Start asked to make, landing on `page`
    /// when it is given, or at the side panel's end `to_side`.
    pub(in crate::app::state) fn create_from_start(&mut self, what: Creation, page: Option<usize>, to_side: bool) {
        let open = match what {
            Creation::Routine => RecordOpen::NewRoutine,
            Creation::QuickCommand => RecordOpen::NewCommand,
        };
        let request = RecordRequest {
            pin_page: page,
            to_side,
            ..RecordRequest::of(open)
        };
        self.open_record_window(request, SettingsOpening::Requested);
    }

    /// Write the routine the editor window holds unwritten, named `name`,
    /// as one step, going where `made` says; then `first_step`, when it is
    /// made with one, as another.
    pub(in crate::app::state) fn write_routine(
        &mut self,
        name: String,
        first_step: Option<Vec<(String, String)>>,
        made: MadeFor,
    ) {
        let change = (RecordEdit::NewRoutine { name: name.clone() }, Phrase::new(copy::STEP_NEW_ROUTINE));
        let Some(routine) = self.commit_record(change, None, false, made) else {
            return;
        };
        if let Some(keys) = first_step {
            let label = Phrase::new(copy::STEP_ADD).with("name", name);
            let edit = RecordEdit::AddStep {
                routine,
                after: None,
                keys,
            };
            self.commit_record((edit, label), None, false, MadeFor::default());
        }
    }
}
