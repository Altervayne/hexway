//! A window that takes files dragged onto it, as links. It answers Link, or
//! Copy where the program they come from offers no link, and never Move: that
//! one answer has the source delete its file. Anything but files on a disk is
//! refused. The callbacks run on the UI thread from OLE's own messages, only
//! note the drag and wake the handler; a drop's file list is read at once, as
//! the source's data is gone once it returns, and the files among them that lie
//! where programs delete theirs later are held open before it does. That read has no time limit: a
//! source that stops answering in the middle of its own drop holds this thread
//! until it does or dies. `IDataObjectAsyncCapability` is not used for it: a
//! source need not offer it, and it asks for the data object to be marshalled to a
//! thread of its own and the drop to be answered before the list is known.

// Submodules.
mod silence;

// -- Std Imports --
use std::cell::{Cell, RefCell};
use std::ffi::OsString;
use std::os::windows::ffi::OsStringExt;
use std::path::PathBuf;

// -- Windows Imports --
use windows::Win32::Foundation::{HWND, POINT, POINTL, S_OK};
use windows::Win32::System::Com::{CLSCTX_INPROC_SERVER, CoCreateInstance, CoTaskMemFree, IDataObject, TYMED_FILE, TYMED_HGLOBAL};
use windows::Win32::System::Ole::{CF_HDROP, DROPEFFECT, DROPEFFECT_COPY, DROPEFFECT_LINK, DROPEFFECT_NONE, IDropTarget, IDropTarget_Impl, ReleaseStgMedium};
use windows::Win32::System::SystemServices::MODIFIERKEYS_FLAGS;
use windows::Win32::UI::Shell::{CLSID_DragDropHelper, IDropTargetHelper};
use windows::core::{Ref, implement};

// -- Crate Imports --
use self::silence::HeardDrag;
use super::held::{HeldFile, hold_files_in, temporary_folders};
use super::{OwnDrag, block_bytes, in_memory};
use crate::hexboard::drop_files;
use crate::platform::clipboard::PastedFiles;
use crate::platform::drop_target::DropTargetRegistration;
use crate::platform::message_loop::with_current_handler;
use crate::platform::system_event::{SystemEvent, note_system_event};
use crate::platform::window::WindowHandle;

/// Where a drag of files from another program is, as last heard.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FileDrag {
    /// Over the window, which takes them.
    Over,
    /// It left the window, or was given up.
    Left,
}

thread_local! {
    static DRAG: Cell<Option<FileDrag>> = const { Cell::new(None) };
    static DROPPED: RefCell<Option<PastedFiles>> = const { RefCell::new(None) };
    static HELD: RefCell<Vec<HeldFile>> = const { RefCell::new(Vec::new()) };
}

/// What a drag of files did since the last call, if anything.
pub fn take_file_drag() -> Option<FileDrag> {
    DRAG.take()
}

/// The files dropped since the last call.
pub fn take_dropped_files() -> Option<PastedFiles> {
    DROPPED.take()
}

/// Those of them that were held open, as their program may delete them.
pub fn take_held_files() -> Vec<HeldFile> {
    HELD.take()
}

/// Wake the handler, now when none is on the stack, else at the next one.
fn wake() {
    note_system_event(SystemEvent::DragHovered);
    with_current_handler(|_| {});
}

/// What to answer a source that offers `offered`.
fn answer(offered: DROPEFFECT) -> DROPEFFECT {
    [DROPEFFECT_LINK, DROPEFFECT_COPY].into_iter().find(|effect| offered.contains(*effect)).unwrap_or(DROPEFFECT_NONE)
}

/// Whether `data` is a list of files.
fn holds_files(data: &IDataObject) -> bool {
    // SAFETY: asks the object about a format that outlives the call.
    unsafe { data.QueryGetData(&in_memory(CF_HDROP.0)) == S_OK }
}

/// The files `data` lists.
fn listed_files(data: &IDataObject) -> PastedFiles {
    // SAFETY: the medium the object fills is read as a block of memory only
    // where it says it is one, while it lives, and is released once at most.
    unsafe {
        let Ok(mut medium) = data.GetData(&in_memory(CF_HDROP.0)) else {
            return PastedFiles::Unread;
        };
        // An object may answer with a medium that was not asked for.
        let in_memory = medium.tymed == TYMED_HGLOBAL.0 as u32;
        let bytes = in_memory.then(|| block_bytes(medium.u.hGlobal)).flatten();
        // Letting go of a file's medium that is ours to free deletes the file:
        // its name alone is freed.
        if medium.tymed == TYMED_FILE.0 as u32 && medium.pUnkForRelease.is_none() {
            CoTaskMemFree(Some(medium.u.lpszFileName.as_ptr().cast()));
        } else {
            ReleaseStgMedium(&mut medium);
        }
        bytes.map_or(PastedFiles::Unread, PastedFiles::List)
    }
}

// ##########
// # Target #
// ##########

/// The COM object a window that takes files registers.
#[implement(IDropTarget)]
struct FileDropTarget {
    window: HWND,
    /// The shell's own, which keeps the source's picture in sight over the
    /// window.
    picture: Option<IDropTargetHelper>,
    /// The drag over the window holds files.
    files: Cell<bool>,
}

impl FileDropTarget {
    fn over(window: HWND) -> FileDropTarget {
        // SAFETY: makes the shell's in-process helper on this thread, which OLE
        // serves.
        let picture = unsafe { CoCreateInstance(&CLSID_DragDropHelper, None, CLSCTX_INPROC_SERVER) }.ok();
        FileDropTarget { window, picture, files: Cell::new(false) }
    }

    /// Answer through `effect` a drag that offers what it holds. Returns the
    /// answer.
    ///
    /// # Safety
    /// `effect` is null or valid, as OLE passes it.
    unsafe fn answer_through(&self, effect: *mut DROPEFFECT) -> DROPEFFECT {
        if effect.is_null() {
            return DROPEFFECT_NONE;
        }
        // SAFETY: the caller's contract; it is not null.
        unsafe {
            *effect = if self.files.get() { answer(*effect) } else { DROPEFFECT_NONE };
            *effect
        }
    }

    fn note(&self, answered: DROPEFFECT) {
        if answered != DROPEFFECT_NONE {
            DRAG.set(Some(FileDrag::Over));
            wake();
        }
    }

    fn note_left(&self) {
        if self.files.take() {
            DRAG.set(Some(FileDrag::Left));
            wake();
        }
    }
}

fn on_screen(point: &POINTL) -> POINT {
    POINT { x: point.x, y: point.y }
}

impl IDropTarget_Impl for FileDropTarget_Impl {
    fn DragEnter(&self, data: Ref<IDataObject>, _keys: MODIFIERKEYS_FLAGS, point: &POINTL, effect: *mut DROPEFFECT) -> windows::core::Result<()> {
        // A file of the shelf over the shelf itself has nowhere to go.
        self.files.set(!OwnDrag::runs() && data.as_ref().is_some_and(holds_files));
        // SAFETY: OLE passes the effect it reads back.
        let answered = unsafe { self.answer_through(effect) };
        let picture = self.picture.as_ref().filter(|_| data.is_some());
        if let (Some(picture), Some(data)) = (picture, data.as_ref()) {
            // SAFETY: the window is live while it is registered, and the rest
            // outlives the call.
            let _ = unsafe { picture.DragEnter(self.window, data, &on_screen(point), answered) };
        }
        HeardDrag::begin(picture.cloned());
        self.note(answered);
        Ok(())
    }

    fn DragOver(&self, _keys: MODIFIERKEYS_FLAGS, point: &POINTL, effect: *mut DROPEFFECT) -> windows::core::Result<()> {
        // SAFETY: as `DragEnter`.
        let answered = unsafe { self.answer_through(effect) };
        if let Some(picture) = HeardDrag::goes_on() {
            // SAFETY: the point outlives the call.
            let _ = unsafe { picture.DragOver(&on_screen(point), answered) };
        }
        self.note(answered);
        Ok(())
    }

    fn DragLeave(&self) -> windows::core::Result<()> {
        if let Some(picture) = HeardDrag::end() {
            // SAFETY: a call without arguments.
            let _ = unsafe { picture.DragLeave() };
        }
        self.note_left();
        Ok(())
    }

    fn Drop(&self, data: Ref<IDataObject>, _keys: MODIFIERKEYS_FLAGS, point: &POINTL, effect: *mut DROPEFFECT) -> windows::core::Result<()> {
        // SAFETY: as `DragEnter`.
        let answered = unsafe { self.answer_through(effect) };
        if let (Some(picture), Some(data)) = (HeardDrag::end(), data.as_ref()) {
            // SAFETY: as `DragEnter`.
            let _ = unsafe { picture.Drop(data, &on_screen(point), answered) };
        }
        let Some(data) = data.as_ref().filter(|_| answered != DROPEFFECT_NONE) else {
            self.note_left();
            return Ok(());
        };
        let files = listed_files(data);
        let paths = match &files {
            PastedFiles::List(bytes) => drop_files::parse(bytes).unwrap_or_default(),
            _ => Vec::new(),
        };
        if paths.is_empty() {
            // SAFETY: answered through above, so not null.
            unsafe { *effect = DROPEFFECT_NONE };
        }
        let paths: Vec<PathBuf> = paths.iter().map(|path| OsString::from_wide(path).into()).collect();
        HELD.set(hold_files_in(&paths, &temporary_folders()));
        self.files.set(false);
        DRAG.set(None);
        DROPPED.set(Some(files));
        wake();
        Ok(())
    }
}

/// Have `window` take files dragged onto it. `None` when OLE refuses it: it
/// then takes them by paste and by the dialog alone.
pub fn register_file_drop_target(window: WindowHandle) -> Option<DropTargetRegistration> {
    match DropTargetRegistration::of(window, FileDropTarget::over(window.hwnd()).into()) {
        Ok(registration) => Some(registration),
        Err(error) => {
            eprintln!("hexway: the shelf could not take drags (hresult 0x{:08X}); files reach it by Paste and Add files", error.code().0 as u32);
            None
        }
    }
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod held_tests;
#[cfg(test)]
mod incoming_tests;
