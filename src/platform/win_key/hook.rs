//! The Windows key hook on its own thread (Sable 6.3): a low-level keyboard
//! hook decides in its callback, never waits on the UI (WK-13), lets a taken
//! Windows key release through only masked by an injected chord whose hotkey
//! grants Hexway the foreground (the WK-3 fix), stands aside for excluded
//! apps (WK-8), never takes a Win press Windows did not register (a game's
//! own hook swallowed it), never asks the shell in its callback, ignores only
//! Hexway's own injected keys (WK-14), and is reinstalled once when Windows
//! silently removes it (WK-12). Its stop is in `stop`.

// Submodules.
#[cfg(test)]
mod callback_tests;
mod pressed;
mod stop;

// -- Std Imports --
use std::cell::RefCell;
use std::sync::{Arc, RwLock};
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

// -- Windows Imports --
use windows::Win32::Foundation::{LPARAM, LRESULT, WAIT_TIMEOUT, WPARAM};
use windows::Win32::System::Threading::GetCurrentThreadId;
use windows::Win32::UI::WindowsAndMessaging::{
    CallNextHookEx, KBDLLHOOKSTRUCT, LLKHF_INJECTED, MSG, MsgWaitForMultipleObjectsEx, PeekMessageW,
    PM_REMOVE, QS_ALLINPUT, SetWindowsHookExW, UnhookWindowsHookEx,
    WH_KEYBOARD_LL, WM_KEYDOWN, WM_QUIT, WM_SYSKEYDOWN,
};

// -- Crate Imports --
use super::gate::{already_down_from, gate_allows, modifiers_down_from, win_held_from};
use super::inject;
use super::rules::{
    HookDirective, HookGate, HookKey, HookRules, VK_LWIN, VK_RWIN, WinChord, WinKeyConfig,
};
use pressed::note_chord;
pub(super) use pressed::take_pressed_chords;
use crate::platform::SystemEvent;
use crate::platform::tray::trace_win_key;
use crate::platform::worker_wakeup::WorkerPoster;

/// How often the hook's health is proven, so a silent removal is noticed
/// within half a minute (WK-12).
const HEALTH_CHECK: Duration = Duration::from_secs(30);
/// A second removal inside this window leaves the hook off until the next
/// start (WK-12).
const REMOVAL_GRACE: Duration = Duration::from_secs(60);

thread_local! {
    static RULES: RefCell<HookRules> = RefCell::new(HookRules::default());
}

/// The live configuration, swapped whole on a change, so the callback takes
/// it with a reference count, never a copy of its exclusion list.
type SharedConfig = Arc<RwLock<Arc<WinKeyConfig>>>;

/// What the callback needs that it cannot hold itself: the live
/// configuration and the host's poster.
struct HookContext {
    config: SharedConfig,
    poster: WorkerPoster,
}

thread_local! {
    static CONTEXT: RefCell<Option<HookContext>> = const { RefCell::new(None) };
    /// The hook thread's id, for its quit message.
    static THREAD_ID: RefCell<Option<u32>> = const { RefCell::new(None) };
}

/// Start the hook thread with `config`, waking `poster`'s window with
/// `SystemEvent::WinChordPressed` when a chord is taken. Returns `None` when
/// the hook cannot be installed.
pub fn start(config: WinKeyConfig, poster: WorkerPoster) -> Option<WinKeyHook> {
    let shared = Arc::new(RwLock::new(Arc::new(config)));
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

/// Replace the hook's live configuration (WK-15: an off switch applies at
/// once). The new value is built and the old one freed outside the lock, so
/// the hook's read never waits on the allocator.
pub fn set_config(hook: &WinKeyHook, config: WinKeyConfig) {
    let config = Arc::new(config);
    let previous = match hook.config.write() {
        Ok(mut held) => std::mem::replace(&mut *held, config),
        Err(_) => return,
    };
    drop(previous);
}

/// The running hook: its thread and live configuration. Dropping posts the
/// thread a quit message and joins it, waiting a moment at most; the hook
/// itself dies with its thread.
pub struct WinKeyHook {
    config: SharedConfig,
    thread_id: u32,
    thread: Option<JoinHandle<()>>,
}

fn hook_main(config: SharedConfig, poster: WorkerPoster, id_sender: std::sync::mpsc::Sender<u32>) {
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
    let is_win = event.vkCode == VK_LWIN || event.vkCode == VK_RWIN;
    let down = wparam_is_down(wparam);
    let injected = event.flags.0 & LLKHF_INJECTED.0 != 0;
    let ours = || injected && inject::is_own_key(event.vkCode, event.dwExtraInfo);
    let (tracked, held_over) = RULES.with(|rules| {
        let rules = rules.borrow();
        (rules.win_down(), rules.holds_over())
    });
    if !is_win && !tracked {
        let swallow = held_over
            && !ours()
            && RULES.with(|rules| rules.borrow_mut().swallows_held_over(event.vkCode, down, injected, event.time));
        if swallow {
            return LRESULT(1);
        }
        return unsafe { CallNextHookEx(None, code, wparam, lparam) };
    }
    // A short read that takes a reference, never a copy.
    let config = CONTEXT.with(|context| {
        context
            .borrow()
            .as_ref()
            .and_then(|context| context.config.read().ok().map(|held| Arc::clone(&held)))
    });
    let Some(config) = config else {
        return unsafe { CallNextHookEx(None, code, wparam, lparam) };
    };
    let ours = ours();
    // Windows' own key state is read only for a tracked hold, where it proves
    // the hold is real: a Win release lost to the lock screen never clears it,
    // and a Win press another hook swallowed is never taken. A Win press and
    // Hexway's own keys need no read.
    let win_held = win_held_from(ours, is_win, tracked, down, inject::windows_key_down);
    if !win_held {
        trace_win_key(|| {
            let pending = RULES.with(|rules| rules.borrow().pending_label());
            format!("hold dropped: Windows reports the Windows key up; pending {pending}")
        });
    }
    let already_down = already_down_from(ours, is_win, tracked, down, || inject::key_down(event.vkCode));
    // Shift, Ctrl and Alt pressed before Win were never seen: a Win press that
    // starts a hold reads them once from Windows' state.
    let modifiers_down = modifiers_down_from(ours, is_win, tracked, down, inject::key_down);
    let key = HookKey { vk: event.vkCode, down, ours, win_held, already_down, modifiers_down, time: event.time };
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

/// Whether the message is a key press, not a release.
fn wparam_is_down(wparam: WPARAM) -> bool {
    matches!(wparam.0 as u32, WM_KEYDOWN | WM_SYSKEYDOWN)
}

/// Whether the hook takes anything now: a switch is on and no excluded app is
/// in front (WK-8).
fn gate_open(config: &WinKeyConfig) -> bool {
    let excluded = &config.exclusions;
    gate_allows(config.takes_anything(), !excluded.is_empty(), || inject::foreground_excluded(excluded))
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::inject::foreground_excluded;
    use crate::platform::foreign::{process_facts, process_of};
    use windows::Win32::UI::WindowsAndMessaging::GetForegroundWindow;

    /// The full path of the program in front, when there is one to read.
    fn front() -> Option<String> {
        // SAFETY: returns the foreground window's handle and takes nothing.
        let path = process_facts(process_of(unsafe { GetForegroundWindow() })?).image_path;
        // The hook reads no path longer than this.
        (!path.is_empty() && path.encode_utf16().count() < 260).then(|| path.to_ascii_lowercase())
    }

    /// The hook's answers for the program in front by its path, its file name,
    /// a part of its name and none; `None` while the front keeps changing.
    fn answers() -> Option<(bool, [bool; 4])> {
        (0..50).find_map(|_| {
            let before = front();
            let path = before.clone().unwrap_or_else(|| r"c:\nobody\nobody.exe".to_owned());
            let name = path.rsplit('\\').next().unwrap_or_default();
            let lists = [vec![path.clone()], vec!["other.exe".to_owned(), name.to_owned()], vec![name[1..].to_owned()], vec![]];
            let given = lists.map(|list| foreground_excluded(&list));
            (front() == before).then_some((before.is_some(), given))
        })
    }

    #[test]
    fn the_program_in_front_is_excluded_by_its_path_or_its_file_name() {
        match answers() {
            Some((true, given)) => assert_eq!(given, [true, true, false, false]),
            Some((false, given)) => assert_eq!(given, [false; 4], "nothing in front"),
            None => println!("the front kept changing: nothing was checked"),
        }
    }
}
