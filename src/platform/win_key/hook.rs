//! The Windows key hook on its own thread (Sable 6.3): a low-level keyboard
//! hook decides in its callback, never waits on the UI (WK-13), lets a taken
//! Windows key release through only masked by an injected chord whose hotkey
//! grants Hexway the foreground (the WK-3 fix), stands aside in fullscreen
//! apps and excluded ones (WK-7, WK-8), ignores only Hexway's own injected
//! keys (WK-14), and is reinstalled once when Windows silently removes it
//! (WK-12).

// -- Std Imports --
use std::cell::RefCell;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, RwLock};
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

// -- Windows Imports --
use windows::Win32::Foundation::{LPARAM, LRESULT, WAIT_TIMEOUT, WPARAM};
use windows::Win32::System::Threading::GetCurrentThreadId;
use windows::Win32::UI::WindowsAndMessaging::{
    CallNextHookEx, KBDLLHOOKSTRUCT, LLKHF_INJECTED, MSG, MsgWaitForMultipleObjectsEx, PeekMessageW,
    PM_REMOVE, PostThreadMessageW, QS_ALLINPUT, SetWindowsHookExW, UnhookWindowsHookEx,
    WH_KEYBOARD_LL, WM_KEYDOWN, WM_QUIT, WM_SYSKEYDOWN,
};

// -- Crate Imports --
use super::inject;
use super::rules::{
    HookDirective, HookGate, HookKey, HookRules, VK_LWIN, VK_RWIN, WinChord, WinKeyConfig,
};
use crate::platform::SystemEvent;
use crate::platform::tray::trace_win_key;
use crate::platform::worker_wakeup::WorkerPoster;

/// How often the hook's health is proven, so a silent removal is noticed
/// within half a minute (WK-12).
const HEALTH_CHECK: Duration = Duration::from_secs(30);
/// A second removal inside this window leaves the hook off until the next
/// start (WK-12).
const REMOVAL_GRACE: Duration = Duration::from_secs(60);

/// The fullscreen-front flag, set on the UI side where the shell's fullscreen
/// reports are delivered.
static FULLSCREEN_FRONT: AtomicBool = AtomicBool::new(false);

/// Note whether a fullscreen window is in front, for the hook's stand-aside
/// (WK-7).
pub fn note_fullscreen_front(open: bool) {
    FULLSCREEN_FRONT.store(open, Ordering::Relaxed);
}

/// The chords pressed and not yet taken, oldest first. The hook thread notes
/// them and the UI thread takes them, so the queue is shared, never per thread.
static PRESSED: Mutex<Vec<WinChord>> = Mutex::new(Vec::new());

thread_local! {
    static RULES: RefCell<HookRules> = RefCell::new(HookRules::default());
}

/// What the callback needs that it cannot hold itself: the live
/// configuration and the host's poster.
struct HookContext {
    config: Arc<RwLock<WinKeyConfig>>,
    poster: WorkerPoster,
}

thread_local! {
    static CONTEXT: RefCell<Option<HookContext>> = const { RefCell::new(None) };
    /// The hook thread's id, for its quit message.
    static THREAD_ID: RefCell<Option<u32>> = const { RefCell::new(None) };
}

/// Note a chord the app takes at the next handler call.
fn note_chord(chord: WinChord) {
    if let Ok(mut pressed) = PRESSED.lock() {
        pressed.push(chord);
    }
}

/// Every chord pressed since the last call, oldest first.
pub(super) fn take_pressed_chords() -> Vec<WinChord> {
    let Ok(mut pressed) = PRESSED.lock() else {
        return Vec::new();
    };
    std::mem::take(&mut *pressed)
}

/// Start the hook thread with `config`, waking `poster`'s window with
/// `SystemEvent::WinChordPressed` when a chord is taken. Returns `None` when
/// the hook cannot be installed.
pub fn start(config: WinKeyConfig, poster: WorkerPoster) -> Option<WinKeyHook> {
    let shared = Arc::new(RwLock::new(config));
    let thread_config = Arc::clone(&shared);
    let (id_sender, id_receiver) = std::sync::mpsc::channel();
    let thread = std::thread::Builder::new()
        .name("win-key-hook".to_owned())
        .spawn(move || hook_main(thread_config, poster, id_sender))
        .ok()?;
    // The thread names itself for its quit message before it can end.
    let thread_id = id_receiver.recv_timeout(Duration::from_secs(2)).ok()?;
    Some(WinKeyHook { config: shared, thread_id, thread: Some(thread) })
}

/// Replace the hook's live configuration (WK-15: an off switch applies at once).
pub fn set_config(hook: &WinKeyHook, config: WinKeyConfig) {
    if let Ok(mut held) = hook.config.write() {
        *held = config;
    }
}

/// The running hook: its thread and live configuration. Dropping posts the
/// thread a quit message and joins it; the hook itself dies with its thread.
pub struct WinKeyHook {
    config: Arc<RwLock<WinKeyConfig>>,
    thread_id: u32,
    thread: Option<JoinHandle<()>>,
}

impl Drop for WinKeyHook {
    fn drop(&mut self) {
        // SAFETY: posts a quit message to the hook thread's queue; no handle.
        unsafe {
            let _ = PostThreadMessageW(self.thread_id, WM_QUIT, WPARAM(0), LPARAM(0));
        }
        if let Some(thread) = self.thread.take() {
            let _ = thread.join();
        }
    }
}

fn hook_main(config: Arc<RwLock<WinKeyConfig>>, poster: WorkerPoster, id_sender: std::sync::mpsc::Sender<u32>) {
    THREAD_ID.with(|id| *id.borrow_mut() = Some(unsafe { GetCurrentThreadId() }));
    let _ = id_sender.send(unsafe { GetCurrentThreadId() });
    CONTEXT.with(|context| *context.borrow_mut() = Some(HookContext { config, poster }));
    // SAFETY: installs a hook on this thread; the handle is released before
    // the thread ends, and the system removes the thread's hooks on exit.
    let mut hook = match unsafe { SetWindowsHookExW(WH_KEYBOARD_LL, Some(keyboard_hook), None, 0) } {
        Ok(hook) => hook,
        Err(_) => {
            eprintln!("hexway: the Windows key hook could not be installed");
            return;
        }
    };
    let mut last_removal: Option<Instant> = None;
    let mut reinstalls = 0u8;
    let mut quit = false;
    while !quit {
        // SAFETY: waits on this thread's own queue with a timeout, so a
        // silently removed hook is proven within HEALTH_CHECK.
        let status = unsafe {
            MsgWaitForMultipleObjectsEx(None, HEALTH_CHECK.as_millis() as u32, QS_ALLINPUT, Default::default())
        };
        if status != WAIT_TIMEOUT {
            // A message waits: drain the queue.
            let mut message = MSG::default();
            loop {
                // SAFETY: pulls one message from this thread's own queue.
                let pulled = unsafe { PeekMessageW(&mut message, None, 0, 0, PM_REMOVE) };
                if !pulled.as_bool() || message.message == WM_QUIT {
                    quit = message.message == WM_QUIT;
                    break;
                }
            }
            continue;
        }
        // Timeout: prove the hook is still installed by unhooking and
        // rehooking; a failed unhook means Windows removed it silently.
        // SAFETY: the handle is this thread's own hook.
        let alive = unsafe { UnhookWindowsHookEx(hook) }.is_ok();
        if !alive {
            let now = Instant::now();
            let recent = last_removal.is_some_and(|at| now.duration_since(at) < REMOVAL_GRACE);
            if reinstalls >= 1 && recent {
                eprintln!("hexway: Windows removed the Windows key hook again; it stays off until Hexway restarts");
                CONTEXT.with(|context| {
                    if let Some(context) = context.borrow().as_ref() {
                        let _ = context.poster.post_signal(SystemEvent::WinKeyHookGone);
                    }
                });
                break;
            }
            last_removal = Some(now);
            reinstalls += 1;
            // SAFETY: re-installs the hook on this thread.
            match unsafe { SetWindowsHookExW(WH_KEYBOARD_LL, Some(keyboard_hook), None, 0) } {
                Ok(rehooked) => {
                    hook = rehooked;
                    // A release may have been lost in the gap, unless Windows
                    // says Win is still down: then the hold keeps its chord.
                    // The routine rehook below keeps its state too.
                    let held = inject::windows_key_down();
                    if !held {
                        RULES.with(|rules| *rules.borrow_mut() = HookRules::default());
                    }
                    trace_win_key(|| {
                        format!("hook reinstalled after a silent removal, Windows key held: {held}, rules reset: {}", !held)
                    });
                    CONTEXT.with(|context| {
                        if let Some(context) = context.borrow().as_ref() {
                            let _ = context.poster.post_signal(SystemEvent::WinKeyHookBack);
                        }
                    });
                }
                Err(_) => break,
            }
            continue;
        }
        // SAFETY: re-installs the hook on this thread.
        match unsafe { SetWindowsHookExW(WH_KEYBOARD_LL, Some(keyboard_hook), None, 0) } {
            Ok(rehooked) => hook = rehooked,
            Err(_) => break,
        }
    }
    // SAFETY: the handle is this thread's own hook, unhooked or dead already.
    let _ = unsafe { UnhookWindowsHookEx(hook) };
    CONTEXT.with(|context| *context.borrow_mut() = None);
    THREAD_ID.with(|id| *id.borrow_mut() = None);
}

/// The low-level keyboard hook: decides in the callback and returns at once,
/// so Windows never removes it for slowness and a hung UI never delays a key.
unsafe extern "system" fn keyboard_hook(code: i32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    if code < 0 {
        return unsafe { CallNextHookEx(None, code, wparam, lparam) };
    }
    // SAFETY: the caller guarantees a KBDLLHOOKSTRUCT for keyboard events.
    let event = unsafe { &*(lparam.0 as *const KBDLLHOOKSTRUCT) };
    let config = CONTEXT.with(|context| {
        context
            .borrow()
            .as_ref()
            .and_then(|context| context.config.read().ok().map(|held| held.clone()))
    });
    let Some(config) = config else {
        return unsafe { CallNextHookEx(None, code, wparam, lparam) };
    };
    let is_win = event.vkCode == VK_LWIN || event.vkCode == VK_RWIN;
    if !is_win && !RULES.with(|rules| rules.borrow().win_down()) {
        return unsafe { CallNextHookEx(None, code, wparam, lparam) };
    }
    let ours = event.flags.0 & LLKHF_INJECTED.0 != 0 && inject::is_own_injection(event.vkCode);
    // Windows' own key state is read only for a tracked hold, where it proves
    // the hold is real: a Win release lost to the lock screen never clears it.
    let win_held = is_win || ours || inject::windows_key_down();
    if !win_held {
        trace_win_key(|| {
            let pending = RULES.with(|rules| rules.borrow().pending_label());
            format!("hold dropped: Windows reports the Windows key up; pending {pending}")
        });
    }
    let key = HookKey {
        vk: event.vkCode,
        down: matches!(wparam.0 as u32, WM_KEYDOWN | WM_SYSKEYDOWN),
        ours,
        win_held,
    };
    let gate = HookGate { take: gate_open(&config) };
    let directive = RULES.with(|rules| rules.borrow_mut().on_key(key, &config, gate));
    match directive {
        HookDirective::Pass => unsafe { CallNextHookEx(None, code, wparam, lparam) },
        HookDirective::Swallow => LRESULT(1),
        HookDirective::FlushInject(injected) => {
            inject::inject_down_up(injected);
            unsafe { CallNextHookEx(None, code, wparam, lparam) }
        }
        HookDirective::TakeChord(chords) => {
            inject::mask_release(RULES.with(|rules| rules.borrow().win_vk()));
            for chord in chords {
                note_chord(chord);
            }
            CONTEXT.with(|context| {
                if let Some(context) = context.borrow().as_ref() {
                    let _ = context.poster.post_signal(SystemEvent::WinChordPressed);
                }
            });
            LRESULT(1)
        }
    }
}

/// Whether the hook takes anything now: a switch is on, no fullscreen window
/// is in front (WK-7), and no excluded app is (WK-8).
fn gate_open(config: &WinKeyConfig) -> bool {
    if !config.takes_anything() || fullscreen_front() {
        return false;
    }
    let excluded = &config.exclusions;
    excluded.is_empty() || !inject::foreground_excluded(excluded)
}

/// Whether a fullscreen window is in front: the shell reported one, and the
/// foreground covers the screen it is on.
fn fullscreen_front() -> bool {
    FULLSCREEN_FRONT.load(Ordering::Relaxed) && crate::platform::fullscreen::foreground_covers_any_screen()
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::super::rules::WinChordMods;
    use super::{WinChord, note_chord, take_pressed_chords};

    #[test]
    fn a_chord_noted_on_the_hook_thread_is_taken_on_another_thread() {
        let _ = take_pressed_chords();
        std::thread::spawn(|| {
            note_chord(WinChord::Start);
            note_chord(WinChord::Number(2, WinChordMods::default()));
        })
        .join()
        .expect("the noting thread");
        assert_eq!(
            take_pressed_chords(),
            vec![WinChord::Start, WinChord::Number(2, WinChordMods::default())]
        );
        assert!(take_pressed_chords().is_empty(), "each chord is taken once");
    }
}
