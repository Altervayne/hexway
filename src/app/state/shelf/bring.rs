//! Bringing files to the shelf: picked in the system's dialog, or pasted. The
//! dialog is modal to the notch's window and pumps messages, and opening the
//! clipboard can send some, so both run outside every handler and leave what
//! they found for the work-results signal. While the dialog is up its card
//! stays open and its window stays, whatever happens around it; what was owed
//! meanwhile is done once it has closed. The clipboard is read on the person's
//! paste and at no other time.

// -- Std Imports --
use std::ffi::OsString;
use std::os::windows::ffi::OsStringExt;
use std::path::PathBuf;
use std::rc::Rc;

// -- Crate Imports --
use super::super::AppState;
use super::super::picture_words::{DIALOG_ALL_FILES, DIALOG_PICTURES};
use super::content::Notice;
use crate::hexboard::drop_files;
use crate::platform::{HeldFile, PastedFiles, PickerWords, SystemEvent, hold_files_in, paste_files, pick_files, temporary_folders};
use crate::ui::copy::SHELF_ADD_TITLE;

/// What a paste brings: the paths of its files, or why there are none.
pub(super) fn pasted_paths(pasted: PastedFiles) -> Result<Vec<PathBuf>, Notice> {
    match pasted {
        PastedFiles::NoFiles => Err(Notice::FilesOnly),
        PastedFiles::Unread => Err(Notice::NotRead),
        PastedFiles::List(bytes) => match drop_files::parse(&bytes) {
            Ok(paths) if paths.is_empty() => Err(Notice::FilesOnly),
            Ok(paths) => Ok(paths.iter().map(|path| OsString::from_wide(path).into()).collect()),
            Err(_) => Err(Notice::NotRead),
        },
    }
}

impl AppState {
    /// Show the system's dialog for files to put on the shelf.
    pub(super) fn pick_shelf_files(&mut self) {
        if self.runs.dialog_open.get() {
            return;
        }
        let Some(owner) = self.shelf.notch.as_ref().map(|instance| instance.handle) else {
            return;
        };
        let catalog = self.catalog();
        let words = PickerWords {
            title: catalog.text(SHELF_ADD_TITLE).to_owned(),
            pictures: catalog.text(DIALOG_PICTURES).to_owned(),
            all_files: catalog.text(DIALOG_ALL_FILES).to_owned(),
            calendars: String::new(),
        };
        let (open, slot) = (Rc::clone(&self.runs.dialog_open), Rc::clone(&self.shelf.picked));
        let poster = self.host.handle().worker_poster();
        open.set(true);
        self.shelf.asking = true;
        let scheduled = self.host.handle().run_outside_handler(move || {
            let picked = pick_files(owner, &words).map_err(|error| error.to_string());
            open.set(false);
            *slot.borrow_mut() = Some(picked);
            let _ = poster.post_signal(SystemEvent::WorkResultsReady);
        });
        if let Err(error) = scheduled {
            self.runs.dialog_open.set(false);
            self.shelf.asking = false;
            eprintln!("hexway: the Open dialog could not be shown: {error}");
        }
    }

    /// Read the files on the clipboard, as the person asked.
    pub(super) fn paste_on_shelf(&mut self) {
        let Some(owner) = self.shelf.notch.as_ref().map(|instance| instance.handle) else {
            return;
        };
        let slot = Rc::clone(&self.shelf.pasted);
        let poster = self.host.handle().worker_poster();
        let scheduled = self.host.handle().run_outside_handler(move || {
            *slot.borrow_mut() = Some(paste_files(owner));
            let _ = poster.post_signal(SystemEvent::WorkResultsReady);
        });
        if let Err(error) = scheduled {
            eprintln!("hexway: the clipboard could not be read: {error}");
        }
    }

    /// Put on the shelf what was picked, pasted or dropped, or say why nothing was.
    /// Those that lie where their programs delete them are copied, read from
    /// `held`.
    pub(super) fn bring_to_shelf(&mut self, brought: Result<Vec<PathBuf>, Notice>, held: Vec<HeldFile>) {
        match brought {
            Ok(paths) => {
                let kept = self.put_on_shelf(paths);
                self.copy_temporary_files(kept, held);
            }
            Err(notice) => {
                self.shelf.end_undo();
                self.shelf.notice = Some(notice);
                self.show_shelf();
                self.clear_away_copies();
            }
        }
    }

    fn hold_and_bring(&mut self, brought: Result<Vec<PathBuf>, Notice>) {
        let held = brought.as_ref().map(|paths| hold_files_in(paths, &temporary_folders())).unwrap_or_default();
        self.bring_to_shelf(brought, held);
    }

    /// Take what the dialog, the clipboard, the writer, a drag and the copies
    /// left for the shelf.
    pub(in crate::app::state) fn drain_shelf_files(&mut self) {
        self.drain_shelf_saves();
        self.drain_shelf_drag();
        self.drain_shelf_copies();
        let pasted = self.shelf.pasted.borrow_mut().take();
        if let Some(pasted) = pasted {
            let pasted = pasted_paths(pasted);
            self.hold_and_bring(pasted);
        }
        let picked = self.shelf.picked.borrow_mut().take();
        let Some(picked) = picked else {
            return;
        };
        self.shelf.asking = false;
        match picked {
            Ok(paths) => self.hold_and_bring(Ok(paths.unwrap_or_default())),
            Err(error) => eprintln!("hexway: {error}"),
        }
        // What the dialog held back: a card that lost the front, and a bar
        // that moved or went.
        self.on_shelf_activation();
        self.follow_notch();
    }
}
