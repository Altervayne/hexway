//! Peeking another process's window as Windows' taskbar does while the
//! pointer rests on its thumbnail: DWM shows the window in place and fades
//! every other one to glass, all but the window named to stay above them.
//! DWM offers this only as an undocumented export of dwmapi.dll, by ordinal
//! (`DwmpActivateLivePreview`, 113), so it is resolved once at run time. A
//! Windows without it turns peeking off for the session, said once on
//! stderr. A window DWM refuses is refused alone; three refusals in a row
//! turn peeking off for the session. Windows' own Peek setting (DWM's
//! `EnableAeroPeek`) is read at each peek, and off refuses it. A minimized,
//! cloaked (a suspended app, another desktop), gone or own window is
//! refused before DWM is asked. The fade is DWM's own animation, as the
//! taskbar's is, so it follows Windows' animation setting rather than
//! Hexway's motion scale.
//!
//! What brings the windows back: `LivePeek` dropping, which every exit of
//! the hover and an unwinding panic run, and `end_any_peek`, which the panic
//! hook runs before a panic can abort at a window procedure's boundary. A
//! process ended from outside (End task, a hard crash) runs neither.

// -- Std Imports --
use std::marker::PhantomData;
use std::sync::OnceLock;
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};

// -- Windows Imports --
use windows::Win32::Foundation::HWND;
use windows::Win32::System::LibraryLoader::{
    GetModuleHandleW, GetProcAddress, LOAD_LIBRARY_SEARCH_SYSTEM32, LoadLibraryExW,
};
use windows::core::{BOOL, HRESULT, PCSTR, w};

// -- Crate Imports --
use super::foreign_window::ForeignWindow;
use super::window_enumeration::is_hexway_window;
use super::window_requests::window_cloaked;
use crate::platform::registry_read::{Hive, dword};
use crate::platform::window::WindowHandle;

/// The export's ordinal in dwmapi.dll.
const ORDINAL: usize = 113;

/// The kind of peek asked for: a window's live preview, the kind a
/// thumbnail's hover asks for.
const PEEK_KIND: u32 = 1;

/// How many refusals in a row turn peeking off for the session.
const MOST_REFUSALS: u32 = 3;

/// Where Windows keeps its Peek setting, per user.
const PEEK_SETTING_KEY: &str = r"Software\Microsoft\Windows\DWM";
const PEEK_SETTING_VALUE: &str = "EnableAeroPeek";

/// `DwmpActivateLivePreview` as Windows 10 and 11 export it: whether to
/// peek, the window peeked, the window kept above the faded ones, the kind of
/// peek, and a value Windows 10 added, passed as zero.
type ActivateLivePreview = unsafe extern "system" fn(BOOL, HWND, HWND, u32, usize) -> HRESULT;

/// The export, once resolved; `None` when this Windows has none.
static ACTIVATE: OnceLock<Option<ActivateLivePreview>> = OnceLock::new();

/// Set once DWM refused peeks too often: peeking stays off for the session.
static PEEK_OFF: AtomicBool = AtomicBool::new(false);

/// DWM's refusals since its last peek.
static REFUSALS: AtomicU32 = AtomicU32::new(0);

/// Why a window was not peeked.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PeekRefusal {
    /// Peeking is off: no export, refused too often, or Windows' Peek
    /// setting is off.
    Off,
    /// The window is gone.
    Gone,
    /// The window is one of Hexway's own.
    Own,
    /// The window is minimized: there is nothing in place to show.
    Minimized,
    /// DWM cloaks the window: a suspended app, or one on another desktop.
    Cloaked,
    /// DWM refused this window.
    Refused,
}

/// A peek up now. Not `Send`: it belongs to the UI thread that asked for it.
/// Dropping it ends the peek and brings every window back.
pub struct LivePeek {
    _not_send: PhantomData<*const ()>,
}

impl LivePeek {
    /// Peek `window`, keeping `above` (the surface its card is on) over the
    /// faded windows.
    pub fn start(window: ForeignWindow, above: WindowHandle) -> Result<LivePeek, PeekRefusal> {
        activate(window, above)?;
        Ok(LivePeek { _not_send: PhantomData })
    }

    /// Peek `window` instead, at once, without the desktop coming back in
    /// between. On a refusal the caller drops this peek, which ends it.
    pub fn switch(&self, window: ForeignWindow, above: WindowHandle) -> Result<(), PeekRefusal> {
        activate(window, above)
    }
}

impl Drop for LivePeek {
    fn drop(&mut self) {
        end_any_peek();
    }
}

/// Bring back every window a peek faded, holding nothing: safe from a panic
/// hook on any thread, and nothing when no peek was ever asked for.
pub fn end_any_peek() {
    let Some(activate) = ACTIVATE.get().copied().flatten() else {
        return;
    };
    // SAFETY: the export takes no handle when it ends a peek; it brings back
    // every window it faded, and does nothing when none is faded.
    unsafe {
        let _ = activate(false.into(), HWND::default(), HWND::default(), PEEK_KIND, 0);
    }
}

/// Whether Windows' Peek setting, as read, lets a window peek: only an
/// explicit 0 turns it off.
fn setting_allows(setting: Option<u32>) -> bool {
    setting != Some(0)
}

/// Ask DWM to peek `window` with `above` kept over the faded windows.
fn activate(window: ForeignWindow, above: WindowHandle) -> Result<(), PeekRefusal> {
    if PEEK_OFF.load(Ordering::Relaxed) {
        return Err(PeekRefusal::Off);
    }
    let activate = ACTIVATE.get_or_init(resolve).ok_or(PeekRefusal::Off)?;
    if !setting_allows(dword(Hive::User, PEEK_SETTING_KEY, PEEK_SETTING_VALUE)) {
        return Err(PeekRefusal::Off);
    }
    if !window.is_alive() {
        return Err(PeekRefusal::Gone);
    }
    if is_hexway_window(window.bits()) {
        return Err(PeekRefusal::Own);
    }
    if window.is_minimized() {
        return Err(PeekRefusal::Minimized);
    }
    if window_cloaked(window) {
        return Err(PeekRefusal::Cloaked);
    }
    // SAFETY: both handles name live top-level windows; the export only
    // changes how DWM composes the desktop until it is ended.
    let result = unsafe { activate(true.into(), window.handle(), above.hwnd(), PEEK_KIND, 0) };
    if let Err(error) = result.ok() {
        let refusals = REFUSALS.fetch_add(1, Ordering::Relaxed) + 1;
        if refusals >= MOST_REFUSALS && !PEEK_OFF.swap(true, Ordering::Relaxed) {
            eprintln!("hexway: DWM refused {refusals} window peeks in a row ({error}); cards do not peek for this session");
        }
        return Err(PeekRefusal::Refused);
    }
    REFUSALS.store(0, Ordering::Relaxed);
    Ok(())
}

/// The export from dwmapi.dll, loaded from the system folder when it is not
/// loaded already; said once when this Windows has none.
fn resolve() -> Option<ActivateLivePreview> {
    // SAFETY: a static module name; a module loaded here stays loaded for the
    // process, so the address stays valid.
    let module = unsafe { GetModuleHandleW(w!("dwmapi.dll")) }
        .or_else(|_| unsafe { LoadLibraryExW(w!("dwmapi.dll"), None, LOAD_LIBRARY_SEARCH_SYSTEM32) });
    // SAFETY: an export looked up by ordinal, passed as the low word of the
    // name pointer as `GetProcAddress` defines.
    let address = module.ok().and_then(|module| unsafe { GetProcAddress(module, PCSTR(ORDINAL as *const u8)) });
    let Some(address) = address else {
        eprintln!("hexway: this Windows offers no window peek; cards do not peek");
        return None;
    };
    // SAFETY: ordinal 113 of dwmapi.dll is `DwmpActivateLivePreview` on
    // Windows 10 and 11, with the signature above.
    Some(unsafe { std::mem::transmute::<unsafe extern "system" fn() -> isize, ActivateLivePreview>(address) })
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::setting_allows;

    #[test]
    fn only_an_explicit_zero_turns_windows_peek_off() {
        assert!(!setting_allows(Some(0)));
        assert!(setting_allows(Some(1)));
        assert!(setting_allows(None), "no value is Windows' default, on");
    }
}
