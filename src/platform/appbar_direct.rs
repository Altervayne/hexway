//! Every appbar message of Hexway's own bars. Through the shell as a rule;
//! but while Hexway's tray holds the role, its window is the one
//! `SHAppBarMessage` finds, and shell32 then hands it a copy no other
//! process can read, so the bars send the copy shell32 builds for
//! Explorer's tray straight to Explorer's own tray window, under a bounded
//! wait that still answers what Explorer sends the bars meanwhile. Explorer
//! answers every copy alike, so a position is taken as set only once the
//! work area stops at the band or Explorer tells the bars their positions
//! changed. A copy that does not land goes through the shell after all,
//! said once for each kind of message. The shell waits on Explorer with no
//! limit; during a quit it is waited for only so long, and not asked at all
//! once Explorer did not answer (`explorer_quit.rs`). A self-check asks a
//! query both ways before Hexway's tray is first, so the two answers can be
//! compared.

// -- Std Imports --
use std::cell::{Cell, RefCell};

// -- Windows Imports --
use windows::Win32::Foundation::{HANDLE, HWND, LPARAM, RECT, WPARAM};
use windows::Win32::System::DataExchange::COPYDATASTRUCT;
use windows::Win32::UI::Shell::{
    ABM_GETTASKBARPOS, ABM_QUERYPOS, ABM_REMOVE, ABM_SETPOS, APPBARDATA, SHAllocShared, SHAppBarMessage, SHFreeShared,
    SHLockShared, SHUnlockShared,
};
use windows::Win32::UI::WindowsAndMessaging::{SMTO_ABORTIFHUNG, SMTO_NORMAL, SendMessageTimeoutW, WM_COPYDATA};

// -- Crate Imports --
use super::appbar_landing::{band_took, forget_band, note_band, position_changes};
use super::explorer_quit::{QUIT, QUIT_CALL_BOUND};
use super::foreign::window_process;
use super::tray::{ExplorerTray, tray_role_held};
use crate::tray::{APPBAR_COPY_SIZE, APPBAR_DATA_SIZE, AppbarData, AppbarRoute, ExchangeHands, appbar_route, exchange};

/// How long a bar waits for Explorer's tray, in milliseconds.
const DIRECT_TIMEOUT: u32 = 1000;

thread_local! {
    static EXPLORER_TRAY: RefCell<ExplorerTray> = RefCell::new(ExplorerTray::default());
    /// The messages, one bit each by number, whose fallback was said.
    static FALLBACKS_SAID: Cell<u32> = const { Cell::new(0) };
}

/// Send `message` for one of Hexway's own appbars, `data` filled as
/// `SHAppBarMessage` takes it. Returns the answer; a message that carries a
/// rectangle leaves the granted one in `data.rc`. UI thread only.
pub(super) fn appbar_message(message: u32, data: &mut APPBARDATA) -> usize {
    let answer = route_message(message, data);
    let window = data.hWnd.0 as isize;
    match message {
        ABM_SETPOS => note_band(window, data.uEdge, data.rc),
        ABM_REMOVE => forget_band(window),
        _ => {}
    }
    answer
}

fn route_message(message: u32, data: &mut APPBARDATA) -> usize {
    if QUIT.silent() {
        return 0;
    }
    let explorer = || EXPLORER_TRAY.with(|tray| tray.try_borrow_mut().ok()?.find());
    match appbar_route(tray_role_held(), explorer) {
        AppbarRoute::Direct(target) => match send_direct(target, message, data) {
            Some(answer) => return answer,
            None => say_fallback(message),
        },
        AppbarRoute::Fallback => say_fallback(message),
        AppbarRoute::Shell => {}
    }
    shell_message(message, data)
}

/// An appbar message's data on its way to another thread and back.
struct SentData(APPBARDATA);

// SAFETY: plain values and a window's handle, which any thread may name.
unsafe impl Send for SentData {}

/// Send `message` through the shell; 0, with `data` as it was, when a quit
/// got no answer.
fn shell_message(message: u32, data: &mut APPBARDATA) -> usize {
    let sent = SentData(*data);
    let made = QUIT.make(QUIT_CALL_BOUND, move || {
        let mut sent = sent;
        // SAFETY: a correctly sized APPBARDATA the caller filled for
        // `message`, kept by this call until it ends.
        let answer = unsafe { SHAppBarMessage(message, &mut sent.0) };
        (answer, sent)
    });
    let Some((answer, filled)) = made else {
        return 0;
    };
    *data = filled.0;
    answer
}

/// Ask `message`, which brings a rectangle back, of `data` both ways while
/// Explorer's tray is the one the shell finds: through the shell, and as the
/// copy built by hand sent straight to Explorer's tray. Returns each
/// rectangle; the copy's is `None` when it did not land or read back.
pub(super) fn query_both_ways(message: u32, data: &APPBARDATA) -> (RECT, Option<RECT>) {
    let mut through_shell = *data;
    // SAFETY: a correctly sized APPBARDATA the caller filled for `message`.
    unsafe { SHAppBarMessage(message, &mut through_shell) };
    let mut through_copy = *data;
    let target = EXPLORER_TRAY.with(|tray| tray.try_borrow_mut().ok()?.find());
    let landed = target.and_then(|target| send_direct(target, message, &mut through_copy));
    (through_shell.rc, landed.map(|_| through_copy.rc))
}

/// Say once per message kind that it went through the shell instead.
fn say_fallback(message: u32) {
    let bit = 1u32.checked_shl(message).unwrap_or(0);
    let said = FALLBACKS_SAID.with(|said| {
        let before = said.get();
        said.set(before | bit);
        before & bit != 0
    });
    if !said {
        eprintln!(
            "hexway: a bar's appbar message (ABM {message}) did not reach Explorer's tray directly, so it went through the shell"
        );
    }
}

/// Send `message` to Explorer's tray window `target`; the answer, or `None`
/// when it did not land.
fn send_direct(target: isize, message: u32, data: &mut APPBARDATA) -> Option<usize> {
    let process = window_process(target)?;
    let fields = AppbarData {
        window: data.hWnd.0 as usize as u32,
        callback: data.uCallbackMessage,
        edge: data.uEdge,
        rect: (data.rc.left, data.rc.top, data.rc.right, data.rc.bottom),
        lparam: data.lParam.0 as i64,
    };
    let carries_rect = matches!(message, ABM_QUERYPOS | ABM_SETPOS | ABM_GETTASKBARPOS);
    let mut hands = DirectHands { target, window: data.hWnd, changes: (0, 0) };
    let exchanged = exchange(&mut hands, &fields, message, carries_rect, process)?;
    if let Some((left, top, right, bottom)) = exchanged.rect {
        data.rc = RECT { left, top, right, bottom };
    }
    if message == ABM_SETPOS && !band_took(data.hWnd.0 as isize, data.uEdge, data.rc, hands.changes) {
        return None;
    }
    Some(exchanged.answer)
}

/// The calls one direct message makes, to Explorer's tray window `target`
/// for the bar `window`.
struct DirectHands {
    target: isize,
    window: HWND,
    /// The count of `ABN_POSCHANGED` before and after the last send.
    changes: (u32, u32),
}

impl ExchangeHands for DirectHands {
    fn make_section(&mut self, bytes: &[u8; APPBAR_DATA_SIZE], process: u32) -> Option<u64> {
        // SAFETY: copies the bytes into a new section whose handle is valid
        // in `process`.
        let handle = unsafe { SHAllocShared(Some(bytes.as_ptr().cast()), APPBAR_DATA_SIZE as u32, process) };
        (!handle.is_invalid()).then_some(handle.0 as usize as u64)
    }

    fn read_section(&mut self, handle: u64, process: u32) -> Option<[u8; APPBAR_DATA_SIZE]> {
        // SAFETY: maps the section through the process it is valid in; the
        // view is read once within its size and unmapped.
        unsafe {
            let view = SHLockShared(section(handle), process);
            if view.is_null() {
                return None;
            }
            let mut bytes = [0u8; APPBAR_DATA_SIZE];
            std::ptr::copy_nonoverlapping(view.cast::<u8>(), bytes.as_mut_ptr(), APPBAR_DATA_SIZE);
            let _ = SHUnlockShared(view);
            Some(bytes)
        }
    }

    fn free_section(&mut self, handle: u64, process: u32) {
        // SAFETY: a section this process made, freed once through the
        // process it is valid in.
        unsafe {
            let _ = SHFreeShared(section(handle), process);
        }
    }

    fn send(&mut self, copy: &[u8; APPBAR_COPY_SIZE]) -> Option<usize> {
        let data = COPYDATASTRUCT { dwData: 0, cbData: copy.len() as u32, lpData: copy.as_ptr() as *mut core::ffi::c_void };
        let mut answer = 0usize;
        let before = position_changes();
        // SAFETY: the copy and its bytes outlive the call, which copies them
        // into Explorer. No SMTO_BLOCK: Explorer sends `ABN_POSCHANGED` to
        // the bars on this waiting thread while it sets a position.
        let sent = unsafe {
            SendMessageTimeoutW(
                HWND(self.target as *mut core::ffi::c_void),
                WM_COPYDATA,
                WPARAM(self.window.0 as usize),
                LPARAM(&data as *const COPYDATASTRUCT as isize),
                SMTO_NORMAL | SMTO_ABORTIFHUNG,
                DIRECT_TIMEOUT,
                Some(&mut answer),
            )
        };
        self.changes = (before, position_changes());
        (sent.0 != 0).then_some(answer)
    }
}

fn section(handle: u64) -> HANDLE {
    HANDLE(handle as usize as *mut core::ffi::c_void)
}
