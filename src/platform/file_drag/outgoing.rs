//! A file dragged out of Hexway, as the shell drags one: its own data object
//! and picture. A plain drag offers copy and link alone, so no target can take
//! the file itself: not the Recycle Bin, nor a program that moves by habit. With
//! Shift down as it starts, move is offered too; copy stays preferred, so it
//! moves only while Shift is still down at the drop. Whatever the drop
//! did, the program that took it did: what it answers is not read, and nothing
//! is deleted for it. The drag pumps messages until the button is let go, Escape
//! or a second button ends it, or it is asked to stop. OLE hears
//! Escape only while the keyboard is this thread's, and the program under the
//! drag may take the front: so the key's own state is read as well, by a timer
//! that lives as long as the drag and each time OLE asks. Windows may hide it
//! while a program run as administrator has the keyboard. A target that hangs in
//! its own drop holds this thread in COM's wait for as long: the bars may not
//! hear the pointer meanwhile, and whatever else is to run outside the handlers
//! waits.

// -- Std Imports --
use std::cell::{Cell, RefCell};
use std::path::Path;
use std::rc::Rc;
use std::time::Duration;

// -- Windows Imports --
use windows::Win32::Foundation::{DRAGDROP_S_CANCEL, DRAGDROP_S_DROP, DRAGDROP_S_USEDEFAULTCURSORS, HWND, S_OK};
use windows::Win32::System::Com::{CoTaskMemFree, IDataObject, STGMEDIUM, STGMEDIUM_0, TYMED_HGLOBAL};
use windows::Win32::System::DataExchange::RegisterClipboardFormatW;
use windows::Win32::System::Ole::{DROPEFFECT, DROPEFFECT_COPY, DROPEFFECT_LINK, DROPEFFECT_MOVE, IDropSource, IDropSource_Impl, ReleaseStgMedium};
use windows::Win32::System::SystemServices::{MK_LBUTTON, MK_MBUTTON, MK_RBUTTON, MODIFIERKEYS_FLAGS};
use windows::Win32::UI::Input::KeyboardAndMouse::{GetAsyncKeyState, VK_ESCAPE, VK_SHIFT};
use windows::Win32::UI::Shell::{BHID_DataObject, CFSTR_PREFERREDDROPEFFECT, SHDoDragDrop, SHParseDisplayName};
use windows::core::{BOOL, HRESULT, HSTRING, implement};

// -- Crate Imports --
use super::{OwnDrag, ThreadTimer, in_memory};
use crate::platform::clipboard::ClipboardBlock;
use crate::platform::jump_lists::{id_list_bytes, shell_item};
use crate::platform::window_region::{cursor_position, mouse_button_held, set_cursor_position};

/// What a drag that starts with Shift down, or without, lets a drop do with
/// the file.
fn offered(shift: bool) -> DROPEFFECT {
    let plain = DROPEFFECT_COPY.0 | DROPEFFECT_LINK.0;
    DROPEFFECT(if shift { plain | DROPEFFECT_MOVE.0 } else { plain })
}

/// Ends a drag before the person does.
#[derive(Clone, Debug, Default)]
pub struct DragStop(Rc<Cell<bool>>);

impl DragStop {
    /// Give the drag up, with nothing dropped.
    pub fn ask(&self) {
        self.0.set(true);
        // The drag's loop asks its source at the next move of the pointer:
        // setting it where it is counts as one. Windows refuses that behind the
        // lock screen: the drag then ends at the first move after it.
        if OwnDrag::runs() && let Some(point) = cursor_position() {
            set_cursor_position(point);
        }
    }

    fn asked(&self) -> bool {
        self.0.get()
    }
}

// ##########
// # Escape #
// ##########

/// How often Escape is looked for during a drag.
const ESCAPE_WAIT: Duration = Duration::from_millis(15);

/// Whether Escape was pressed since the last look.
type EscapeKey = fn() -> bool;

thread_local! {
    /// The drag Escape ends, and how the key is read.
    static ENDED_BY_ESCAPE: RefCell<Option<(DragStop, EscapeKey)>> = const { RefCell::new(None) };
}

/// Whether a key in `state` is down, or went down and up since the last query.
fn was_pressed(state: i16) -> bool {
    state as u16 & 0x8001 != 0
}

/// Whether Escape is down or was pressed since the last look, whichever window
/// has the keyboard.
fn escape_pressed() -> bool {
    // SAFETY: a query of one key's state.
    was_pressed(unsafe { GetAsyncKeyState(i32::from(VK_ESCAPE.0)) })
}

/// Has Escape end a drag for as long as it lives.
struct EscapeWatch {
    _timer: Option<ThreadTimer>,
}

impl EscapeWatch {
    fn begin(stop: &DragStop, key: EscapeKey) -> EscapeWatch {
        ENDED_BY_ESCAPE.set(Some((stop.clone(), key)));
        EscapeWatch { _timer: ThreadTimer::every(ESCAPE_WAIT, look_for_escape) }
    }
}

impl Drop for EscapeWatch {
    fn drop(&mut self) {
        ENDED_BY_ESCAPE.set(None);
    }
}

unsafe extern "system" fn look_for_escape(_window: HWND, _message: u32, _timer: usize, _time: u32) {
    let watched = ENDED_BY_ESCAPE.with_borrow(Clone::clone);
    if let Some((stop, key)) = watched && key() {
        stop.ask();
    }
}

/// The shell's own ID list of the file at `path`, or why there is none, as
/// where nothing is there. It asks the disk or the network: call it off the UI
/// thread, on one that has entered COM.
pub fn file_id_list(path: &Path) -> Result<Vec<u8>, u32> {
    let mut list = std::ptr::null_mut();
    // SAFETY: the name outlives the call; the list it allocates is copied, then
    // freed once.
    unsafe {
        SHParseDisplayName(&HSTRING::from(path.as_os_str()), None, &mut list, 0, None).map_err(|error| error.code().0 as u32)?;
        let bytes = id_list_bytes(list);
        CoTaskMemFree(Some(list as *const core::ffi::c_void));
        Ok(bytes)
    }
}

/// The shell's data object for the file of `list`, with copy preferred:
/// what a drop does where no key says otherwise.
fn file_data(list: &[u8]) -> windows::core::Result<IDataObject> {
    // SAFETY: COM is entered on this thread.
    let item = unsafe { shell_item(list) }.ok_or_else(windows::core::Error::empty)?;
    // SAFETY: the format's name is a constant. The block goes with the medium,
    // which the data object frees once it took it, and which is freed here
    // where it did not.
    unsafe {
        let data: IDataObject = item.BindToHandler(None, &BHID_DataObject)?;
        let format = in_memory(RegisterClipboardFormatW(CFSTR_PREFERREDDROPEFFECT) as u16);
        let block = ClipboardBlock::holding(&DROPEFFECT_COPY.0.to_le_bytes()).map_err(|_| windows::core::Error::from_thread())?;
        let mut medium = STGMEDIUM { tymed: TYMED_HGLOBAL.0 as u32, u: STGMEDIUM_0 { hGlobal: block.into_raw() }, ..Default::default() };
        if let Err(error) = data.SetData(&format, &medium, true) {
            ReleaseStgMedium(&mut medium);
            return Err(error);
        }
        Ok(data)
    }
}

// ##########
// # Source #
// ##########

/// Says when the drag goes on, drops or ends.
#[implement(IDropSource)]
struct DragSource {
    stop: DragStop,
    escape_key: EscapeKey,
}

impl IDropSource_Impl for DragSource_Impl {
    fn QueryContinueDrag(&self, escape: BOOL, keys: MODIFIERKEYS_FLAGS) -> HRESULT {
        if self.stop.asked() || escape.as_bool() || (self.escape_key)() || keys.contains(MK_RBUTTON) || keys.contains(MK_MBUTTON) {
            DRAGDROP_S_CANCEL
        } else if keys.contains(MK_LBUTTON) {
            S_OK
        } else {
            DRAGDROP_S_DROP
        }
    }

    fn GiveFeedback(&self, _effect: DROPEFFECT) -> HRESULT {
        DRAGDROP_S_USEDEFAULTCURSORS
    }
}

/// Whether Shift is down now, whichever window has the keyboard.
fn shift_is_down() -> bool {
    // SAFETY: a query of one key's state; the high bit says held.
    unsafe { GetAsyncKeyState(i32::from(VK_SHIFT.0)) < 0 }
}

/// Drag the file of `list` until it is dropped or given up, `stop` ending it
/// sooner. It pumps messages: call it only from `run_outside_handler`. With no
/// button held any more there is no drag.
pub fn drag_file_out(list: &[u8], stop: &DragStop) {
    if stop.asked() || !mouse_button_held() {
        return;
    }
    let effects = offered(shift_is_down());
    let dragged = file_data(list).and_then(|data| {
        let source: IDropSource = DragSource { stop: stop.clone(), escape_key: escape_pressed }.into();
        let _own = OwnDrag::begin();
        // A press from before the drag is not one of it.
        escape_pressed();
        let _escape = EscapeWatch::begin(stop, escape_pressed);
        // SAFETY: both objects outlive the call, which runs on the thread that
        // made them, with OLE entered.
        unsafe { SHDoDragDrop(None, &data, &source, effects) }
    });
    if let Err(error) = dragged {
        eprintln!("hexway: a file could not be dragged off the shelf (hresult 0x{:08X})", error.code().0 as u32);
    }
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod outgoing_tests;
