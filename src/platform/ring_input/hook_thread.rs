//! The life of a low-level hook on its own thread, shared by the ring's two.
//! Starting waits for nothing. Letting go ends the thread at once, unless a
//! press it swallowed is still held: then it stays until that press ends, so
//! the app never gets the tail of it, and can be taken up again meanwhile. A
//! hook Windows removes silently is put back within half a minute. Dropping
//! the owner ends the thread whatever is held, waiting a moment at most.

// -- Std Imports --
use std::sync::Arc;
use std::sync::atomic::{AtomicU8, AtomicU32, Ordering};
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

// -- Windows Imports --
use windows::Win32::Foundation::{LPARAM, LRESULT, WPARAM};
use windows::Win32::System::Threading::GetCurrentThreadId;
use windows::Win32::UI::WindowsAndMessaging::{
    GetMessageW, HHOOK, KillTimer, MSG, PM_NOREMOVE, PeekMessageW, PostThreadMessageW, SetTimer, SetWindowsHookExW,
    UnhookWindowsHookEx, WINDOWS_HOOK_ID, WM_NULL, WM_TIMER,
};

// -- Crate Imports --
use crate::platform::bounded_join::{WATCH_STOP_LIMIT, join_by};

/// How often the hook is installed afresh, in case Windows removed it.
const HEALTH_CHECK: Duration = Duration::from_secs(30);
/// How long a press may be held on after the hook was let go.
const LONGEST_HOLD: Duration = Duration::from_secs(10);

// What the owner asks of the thread, and the thread's own last word.
const RUNNING: u8 = 0;
const LETTING_GO: u8 = 1;
const STOPPING: u8 = 2;
const ENDED: u8 = 3;

/// One hook: what Windows calls, and what its thread asks of it. Every part
/// runs on the hook's thread.
pub(super) struct HookJob {
    pub(super) name: &'static str,
    pub(super) kind: WINDOWS_HOOK_ID,
    pub(super) procedure: unsafe extern "system" fn(i32, WPARAM, LPARAM) -> LRESULT,
    /// Run once the hook is in, and again whenever the owner wakes the thread
    /// or the hook is installed afresh.
    pub(super) look: fn(),
    /// Whether a swallowed press still waits for its release.
    pub(super) holds: fn() -> bool,
    /// Windows had removed the hook: releases may have gone by.
    pub(super) forget: fn(),
    /// The hook could not be installed or put back; the thread then ends.
    pub(super) lost: fn(),
}

#[derive(Default)]
struct Word {
    phase: AtomicU8,
    /// 0 until the thread can be woken, and once it ended.
    thread_id: AtomicU32,
}

impl Word {
    fn change(&self, from: u8, to: u8) -> bool {
        self.phase.compare_exchange(from, to, Ordering::SeqCst, Ordering::SeqCst).is_ok()
    }
}

/// A running hook's thread.
pub(super) struct HookThread {
    name: &'static str,
    word: Arc<Word>,
    thread: Option<JoinHandle<()>>,
}

impl HookThread {
    /// Start the thread: it runs `prepare`, then installs the hook. `None`
    /// when Windows gives no thread.
    pub(super) fn start(job: HookJob, prepare: impl FnOnce() + Send + 'static) -> Option<HookThread> {
        let (name, word) = (job.name, Arc::new(Word::default()));
        let shared = Arc::clone(&word);
        let thread = std::thread::Builder::new()
            .name(name.to_owned())
            .spawn(move || {
                prepare();
                hook_main(&job, &shared);
                shared.thread_id.store(0, Ordering::SeqCst);
                shared.phase.store(ENDED, Ordering::SeqCst);
            })
            .ok()?;
        Some(HookThread { name, word, thread: Some(thread) })
    }

    /// Take the thread up again and wake it. Returns `false` when it has
    /// ended, so a new one is needed.
    pub(super) fn resume(&self) -> bool {
        let runs = self.word.change(LETTING_GO, RUNNING) || self.word.phase.load(Ordering::SeqCst) == RUNNING;
        self.wake();
        runs
    }

    /// Let the thread end as soon as nothing it swallowed is held.
    pub(super) fn let_go(&self) {
        self.word.change(RUNNING, LETTING_GO);
        self.wake();
    }

    /// Wake the thread. Before it published its id it needs no wake: it reads
    /// the phase after publishing.
    fn wake(&self) {
        let thread_id = self.word.thread_id.load(Ordering::SeqCst);
        if thread_id != 0 {
            // SAFETY: posts an empty message to a thread's queue; no handle.
            let _ = unsafe { PostThreadMessageW(thread_id, WM_NULL, WPARAM(0), LPARAM(0)) };
        }
    }
}

#[cfg(test)]
impl HookThread {
    /// The thread's own handle, while its owner holds it.
    pub(super) fn handle(&self) -> Option<windows::Win32::Foundation::HANDLE> {
        use std::os::windows::io::AsRawHandle;
        self.thread.as_ref().map(|thread| windows::Win32::Foundation::HANDLE(thread.as_raw_handle()))
    }
}

impl Drop for HookThread {
    fn drop(&mut self) {
        self.word.phase.store(STOPPING, Ordering::SeqCst);
        self.wake();
        let Some(thread) = self.thread.take() else {
            return;
        };
        if join_by(thread, Instant::now() + WATCH_STOP_LIMIT).is_err() {
            eprintln!("hexway: the {} thread did not stop in time; leaving it to the process exit", self.name);
        }
    }
}

/// The thread: its queue made and its id published, the hook installed, then
/// messages waited on until its owner lets it go.
fn hook_main(job: &HookJob, word: &Word) {
    let mut message = MSG::default();
    // SAFETY: makes this thread's message queue, so no wake posted from now
    // on is lost.
    let _ = unsafe { PeekMessageW(&mut message, None, 0, 0, PM_NOREMOVE) };
    // SAFETY: reads this thread's own id.
    word.thread_id.store(unsafe { GetCurrentThreadId() }, Ordering::SeqCst);
    let Some(mut hook) = install(job) else {
        return say_lost(job, word);
    };
    let mut let_go_at = None;
    let mut timer = 0;
    loop {
        (job.look)();
        let wait = match word.phase.load(Ordering::SeqCst) {
            RUNNING => {
                let_go_at = None;
                HEALTH_CHECK
            }
            LETTING_GO => {
                let left = LONGEST_HOLD.saturating_sub(let_go_at.get_or_insert_with(Instant::now).elapsed());
                if left.is_zero() || !(job.holds)() {
                    // Taken up again just now, it runs on.
                    if word.change(LETTING_GO, ENDED) {
                        break;
                    }
                    continue;
                }
                left
            }
            _ => break,
        };
        // SAFETY: a timer of this thread's queue; one with the same id is
        // replaced.
        timer = unsafe { SetTimer(None, timer, wait.as_millis() as u32, None) };
        // SAFETY: waits on this thread's own queue. The hook runs inside the
        // wait, which returns only for a posted message or the timer: a mouse
        // move costs its callback and nothing more.
        if unsafe { GetMessageW(&mut message, None, 0, 0) }.0 <= 0 {
            break;
        }
        if message.message != WM_TIMER {
            continue;
        }
        // The new hook goes in before the old one goes, so no event passes
        // between the two; this thread runs neither meanwhile.
        let Some(fresh) = install(job) else {
            // SAFETY: the handle is this thread's own hook, or one already gone.
            let _ = unsafe { UnhookWindowsHookEx(hook) };
            return say_lost(job, word);
        };
        // SAFETY: as above.
        if unsafe { UnhookWindowsHookEx(hook) }.is_err() {
            (job.forget)();
        }
        hook = fresh;
    }
    // SAFETY: the timer is this thread's own; none has the id 0.
    let _ = unsafe { KillTimer(None, timer) };
    // SAFETY: the handle is this thread's own hook.
    let _ = unsafe { UnhookWindowsHookEx(hook) };
}

/// Have this hook's thread look again at what it holds: called by a callback
/// that swallowed a release, since the callback alone never ends the wait.
pub(super) fn wake_own_thread() {
    // SAFETY: posts an empty message to this thread's own queue; no handle.
    let _ = unsafe { PostThreadMessageW(GetCurrentThreadId(), WM_NULL, WPARAM(0), LPARAM(0)) };
}

/// The thread ends with no hook. The owner is told once a resume is refused,
/// so a ring that opens now starts a new thread.
fn say_lost(job: &HookJob, word: &Word) {
    word.phase.store(ENDED, Ordering::SeqCst);
    (job.lost)();
}

/// Install the hook on this thread, or say it could not be.
fn install(job: &HookJob) -> Option<HHOOK> {
    // SAFETY: installs a hook on this thread, which removes it before it
    // ends; the system removes a thread's hooks at its end anyway.
    let hook = unsafe { SetWindowsHookExW(job.kind, Some(job.procedure), None, 0) };
    if hook.is_err() {
        eprintln!("hexway: the {} hook could not be installed", job.name);
    }
    hook.ok()
}
