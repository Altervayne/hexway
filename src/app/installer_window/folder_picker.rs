//! Windows' folder picker over the installer's window. It pumps a modal loop
//! of its own, so it runs outside every handler, from a posted message; what
//! it picked waits in a slot this thread owns and a posted wake brings it to
//! the driver, read again on any later wake, so a wake lost on the way loses
//! nothing. While the picker is up the window takes no action at all: a
//! close from the taskbar, which still reaches it, would end the loop under
//! the picker.

// -- Std Imports --
use std::cell::{Cell, RefCell};
use std::path::PathBuf;
use std::rc::Rc;

// -- Crate Imports --
use super::{InstallerDriver, InstallerHost};
use crate::platform::{PickKind, PickerWords, WorkerMessage, pick_path_in};
use crate::ui::InstallerAction;

/// The wake a pick sends, apart from the worker's reports.
const PICKED: u32 = 1;

/// What a pick came to: a folder, none when the person cancelled, or why the
/// picker failed.
type Picked = Result<Option<PathBuf>, String>;

/// Whether the picker is up, and what it picked, both on the UI thread only.
#[derive(Default)]
pub(super) struct FolderPicker {
    open: Rc<Cell<bool>>,
    picked: Rc<RefCell<Option<Picked>>>,
}

impl FolderPicker {
    /// `action`, or none while the picker is up: the window acts on
    /// nothing under it.
    pub(super) fn let_through(&self, action: InstallerAction) -> InstallerAction {
        if self.open.get() { InstallerAction::None } else { action }
    }

    /// Whether a close from outside may reach the window: never while the
    /// picker is up, whose loop it would end.
    pub(super) fn lets_close(&self) -> bool {
        !self.open.get()
    }
}

impl<D: InstallerDriver> InstallerHost<D> {
    /// Show the picker titled `title`, opening in `start`, once.
    pub(super) fn pick_folder(&mut self, title: String, start: PathBuf) {
        if self.picker.open.get() {
            return;
        }
        let words = PickerWords { title, pictures: String::new(), all_files: String::new(), calendars: String::new() };
        let (open, slot, owner, poster) =
            (Rc::clone(&self.picker.open), Rc::clone(&self.picker.picked), self.handle, self.handle.worker_poster());
        open.set(true);
        let scheduled = self.handle.run_outside_handler(move || {
            let picked = pick_path_in(owner, &words, PickKind::Folder, Some(&start)).map_err(|error| error.to_string());
            open.set(false);
            *slot.borrow_mut() = Some(picked);
            let _ = poster.post(WorkerMessage { code: PICKED, payload: 0 });
        });
        if let Err(error) = scheduled {
            self.picker.open.set(false);
            self.driver.note(format!("hexway: the folder picker could not be shown: {error}"));
        }
    }

    /// Hand what the picker picked to the driver, when it picked.
    pub(super) fn take_pick(&mut self) {
        let picked = self.picker.picked.borrow_mut().take();
        if let Some(picked) = picked {
            let reply = self.driver.folder_picked(picked);
            self.answer(reply);
        }
    }
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::FolderPicker;
    use crate::ui::InstallerAction;

    #[test]
    fn nothing_acts_and_nothing_closes_the_window_while_the_picker_is_up() {
        let picker = FolderPicker::default();
        let begin = InstallerAction::Begin { start_with_windows: false, start_menu: true, desktop: false, modules: 0, delete_history: false, look_for_updates: Some(true) };
        assert_eq!(picker.let_through(begin.clone()), begin);
        assert!(picker.lets_close());
        picker.open.set(true);
        for action in [begin, InstallerAction::Leave, InstallerAction::Stop, InstallerAction::Language("fr".to_owned())] {
            assert_eq!(picker.let_through(action), InstallerAction::None);
        }
        assert!(!picker.lets_close());
    }
}
