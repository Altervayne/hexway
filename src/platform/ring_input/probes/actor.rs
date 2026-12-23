//! A running part, as the probe sees it: its lines, the words it is sent, and
//! why it did not come when it did not.

// -- Std Imports --
use std::path::PathBuf;
use std::process::Child;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::{Duration, Instant};

// -- Windows Imports --
use windows::Win32::Foundation::{HWND, LPARAM, WPARAM};
use windows::Win32::UI::WindowsAndMessaging::PostMessageW;

// -- Crate Imports --
use super::part::{COULD_NOT_SPEAK, SETTLE};
use super::stage::end_task;
use super::{hands, pause};
use crate::platform::{CpuLoadSampler, process_facts, sample_system_memory_load};

/// How long an actor may take to show its window: a machine just signed in to
/// reads this whole program from its disk first.
const SLOWEST_START: Duration = Duration::from_secs(90);
/// How long an answer may take that a rested machine gives at once.
pub(super) const PATIENCE: u64 = 10_000;

/// An actor's process and window. Dropping it ends the process.
pub(super) struct Actor {
    folder: PathBuf,
    pub(super) name: String,
    /// `None` when a task started it.
    child: Option<Child>,
    /// Its window's handle bits.
    pub(super) window: isize,
}

impl Actor {
    /// The actor once its window is up. Breaks with what became of it when it
    /// does not come.
    pub(super) fn ready(folder: PathBuf, name: &str, child: Option<Child>) -> Actor {
        let mut actor = Actor { folder, name: name.to_owned(), child, window: 0 };
        let (started, mut processor) = (Instant::now(), CpuLoadSampler::new());
        loop {
            let ended = actor.ended();
            if let Some(line) = actor.starting("ready").pop() {
                actor.window = line.split(' ').nth(1).and_then(|bits| bits.parse().ok()).expect("its window");
                return actor;
            }
            if ended.is_some() || started.elapsed() >= SLOWEST_START {
                panic!(
                    "{name} did not show its window within {:.1?}: {}; it said {:?}; in front is {}; the PC was {} % busy, {} % of its memory taken",
                    started.elapsed(),
                    ended.unwrap_or_else(|| "its process is still starting".to_owned()),
                    actor.lines(),
                    hands::describe(hands::in_front()),
                    processor.sample(),
                    sample_system_memory_load(),
                );
            }
            pause(20);
        }
    }

    /// How its process ended, `None` while it runs or before a task began it.
    fn ended(&mut self) -> Option<String> {
        if let Some(broken) = self.broke() {
            return Some(format!("it broke ({broken})"));
        }
        if let Some(child) = &mut self.child {
            let status = child.try_wait().ok().flatten()?;
            let reason = if status.code() == Some(COULD_NOT_SPEAK) { ", it could not write its lines" } else { "" };
            return Some(format!("its process ended with {status}{reason}"));
        }
        let process: u32 = self.starting("started").pop()?.split(' ').nth(1)?.parse().ok()?;
        (process_facts(process).start_time == 0).then(|| "its process ended".to_owned())
    }

    /// Every whole line it has said, with when it happened.
    pub(super) fn timed_lines(&self) -> Vec<(u64, String)> {
        let said = std::fs::read_to_string(self.folder.join(format!("{}.txt", self.name))).unwrap_or_default();
        let whole = said.rfind('\n').map_or(0, |end| end + 1);
        let parts = said[..whole].lines().filter_map(|line| line.split_once(' '));
        parts.filter_map(|(time, line)| Some((time.parse().ok()?, line.to_owned()))).collect()
    }

    /// Every whole line it has said.
    pub(super) fn lines(&self) -> Vec<String> {
        self.timed_lines().into_iter().map(|(_, line)| line).collect()
    }

    fn starting(&self, start: &str) -> Vec<String> {
        self.lines().into_iter().filter(|line| line.starts_with(start)).collect()
    }

    /// How many times it said exactly `line`.
    pub(super) fn count(&self, line: &str) -> usize {
        self.lines().iter().filter(|said| *said == line).count()
    }

    /// The newest line that starts with `start`, waited for.
    pub(super) fn wait_for(&self, start: &str, milliseconds: u64) -> Option<String> {
        self.wait_for_more(start, 0, milliseconds)
    }

    /// As `wait_for`, once more than `seen` lines start so.
    pub(super) fn wait_for_more(&self, start: &str, seen: usize, milliseconds: u64) -> Option<String> {
        let until = Instant::now() + Duration::from_millis(milliseconds);
        loop {
            let mut found = self.starting(start);
            if found.len() > seen {
                return found.pop();
            }
            if Instant::now() >= until {
                return None;
            }
            pause(10);
        }
    }

    /// Wait until it has handled everything sent to it so far. Returns
    /// whether it did in time.
    pub(super) fn settle(&self) -> bool {
        static ASKED: AtomicUsize = AtomicUsize::new(1);
        let number = ASKED.fetch_add(1, Ordering::Relaxed);
        let window = HWND(self.window as *mut core::ffi::c_void);
        // SAFETY: posts a number to an actor's window; a gone one fails it.
        let _ = unsafe { PostMessageW(Some(window), SETTLE, WPARAM(number), LPARAM(0)) };
        let until = Instant::now() + Duration::from_millis(PATIENCE);
        while self.count(&format!("settled {number}")) == 0 {
            if Instant::now() >= until {
                return false;
            }
            pause(10);
        }
        true
    }

    /// What it said when it broke, if it did.
    pub(super) fn broke(&self) -> Option<String> {
        self.starting("broke").pop()
    }

    /// Tell it to go: its window gets `GO`.
    pub(super) fn go(&self) {
        std::fs::write(self.folder.join(format!("{}.go", self.name)), "").expect("a word file");
    }
}

impl Drop for Actor {
    fn drop(&mut self) {
        let _ = std::fs::write(self.folder.join(format!("{}.stop", self.name)), "");
        let Some(mut child) = self.child.take() else {
            pause(500);
            return end_task();
        };
        let until = Instant::now() + Duration::from_secs(3);
        while Instant::now() < until && matches!(child.try_wait(), Ok(None)) {
            pause(20);
        }
        let _ = child.kill();
        let _ = child.wait();
    }
}
