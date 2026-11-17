//! Watching the consent store on a thread of its own: one change
//! notification per capability's key, its subtree included (an app's first
//! use creates its entry), each signalling an event, waited on together with
//! a stop handle. A key that fires is armed again at once, before anything
//! reads it, so a write during a read fires once more rather than being
//! lost; a burst then settles for the folder watch's delay before the
//! callback hears which capabilities changed. A key that will not arm again
//! is said deaf, once on the error stream, and tried again on a backoff
//! capped at a minute: until it arms, the callback hears it is deaf, so its
//! indicator reads as unknown rather than going quiet. A capability whose key
//! does not exist yet is watched for through the consent store's own key,
//! and adopted when it appears. Idle costs one blocked thread. The stop is a
//! sentinel thread's handle, as the folder watch's is.

// -- Std Imports --
use std::io;
use std::os::windows::io::AsRawHandle;
use std::sync::mpsc::{Sender, channel};
use std::thread::{self, JoinHandle};
use std::time::Instant;

// -- Windows Imports --
use windows::Win32::Foundation::HANDLE;

// -- Crate Imports --
use crate::platform::bounded_join::{WATCH_STOP_LIMIT, finish_watch_by};
use super::ConsentCapability;
use super::registry_watch::RegistryWatch;
use crate::platform::folder_watch::{Debounce, WatchEvent};

/// The first wait before a deaf key is armed again, and the longest.
pub(super) const FIRST_RETRY_MILLISECONDS: u32 = 1000;
pub(super) const LONGEST_RETRY_MILLISECONDS: u32 = 60_000;

/// What one wait of the watch returned.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Woken {
    /// The key of the capability at this index changed.
    Key(usize),
    /// The consent store's own key changed: a capability's key may exist now.
    Store,
    /// The wait ran out with no change.
    Quiet,
    /// The stop, or a failed wait.
    Stopped,
}

/// What the watch loop needs of the keys.
pub(super) trait KeyWatch {
    fn wait(&mut self, milliseconds: u32) -> Woken;
    /// Arm the key at `index` again. Returns whether it is armed.
    fn rearm(&mut self, index: usize) -> bool;
    /// Watch every capability's key that exists now and was not watched,
    /// and the store again. Returns which were newly watched.
    fn adopt(&mut self) -> [bool; 3];
}

/// What the loop keeps between waits.
#[derive(Default)]
struct WatchState {
    changed: [bool; 3],
    deaf: [bool; 3],
    said: [bool; 3],
    retry: u32,
}

impl WatchState {
    /// The key at `index` fired: armed again, or deaf.
    fn armed(&mut self, index: usize, armed: bool) {
        let Some(changed) = self.changed.get_mut(index) else {
            return;
        };
        *changed = true;
        if armed {
            self.deaf[index] = false;
            return;
        }
        self.deaf[index] = true;
        self.retry = FIRST_RETRY_MILLISECONDS;
        if !std::mem::replace(&mut self.said[index], true) {
            let name = ConsentCapability::ALL[index].key_name();
            eprintln!("hexway: the {name} indicator stopped following changes; it reads as unknown until it is watched again");
        }
    }
}

/// The watch's loop until the stop: each change re-arms its key, then a
/// burst settles and `on_change` hears which capabilities changed and which
/// are deaf. The first call comes before any wait, so the state is read once
/// at the start.
pub(super) fn watch_keys(keys: &mut dyn KeyWatch, on_change: &mut dyn FnMut([bool; 3], [bool; 3])) {
    on_change([true; 3], [false; 3]);
    let mut state = WatchState { retry: FIRST_RETRY_MILLISECONDS, ..WatchState::default() };
    let mut debounce = Debounce::Idle;
    loop {
        let deafened = state.deaf.contains(&true);
        let wait = if deafened && debounce == Debounce::Idle { state.retry } else { debounce.wait_milliseconds() };
        let event = match keys.wait(wait) {
            Woken::Key(index) => {
                let armed = keys.rearm(index);
                state.armed(index, armed);
                WatchEvent::Changed
            }
            Woken::Store => {
                for (index, adopted) in keys.adopt().into_iter().enumerate() {
                    if adopted {
                        state.armed(index, true);
                    }
                }
                WatchEvent::Changed
            }
            Woken::Quiet if deafened && debounce == Debounce::Idle => {
                for index in 0..3 {
                    if state.deaf[index] && keys.rearm(index) {
                        state.armed(index, true);
                    }
                }
                state.retry = state.retry.saturating_mul(2).min(LONGEST_RETRY_MILLISECONDS);
                if state.changed.contains(&true) {
                    on_change(std::mem::take(&mut state.changed), state.deaf);
                }
                continue;
            }
            Woken::Quiet => WatchEvent::Quiet,
            Woken::Stopped => return,
        };
        let (next, fire) = debounce.step(event);
        debounce = next;
        if fire {
            on_change(std::mem::take(&mut state.changed), state.deaf);
        }
    }
}

/// A running watch of the consent store. Dropping it stops the watch and
/// joins both of its threads.
pub struct ConsentWatch {
    stop_sender: Option<Sender<()>>,
    watcher: Option<JoinHandle<()>>,
    sentinel: Option<JoinHandle<()>>,
}

impl ConsentWatch {
    /// Watch the three capabilities, calling `on_change` on the watch thread
    /// once at the start and then once per settled burst or retry, with
    /// which of them changed and which are deaf, in
    /// `ConsentCapability::index` order.
    pub fn spawn(mut on_change: impl FnMut([bool; 3], [bool; 3]) + Send + 'static) -> io::Result<ConsentWatch> {
        let (stop_sender, stop_receiver) = channel::<()>();
        let sentinel = thread::Builder::new().name("consent-watch-stop".to_owned()).spawn(move || {
            // Returns once the sender drops; nothing is ever sent.
            let _ = stop_receiver.recv();
        })?;
        // The raw handle crosses as integer bits: it stays valid while
        // `sentinel` is held here.
        let stop_bits = sentinel.as_raw_handle() as isize;
        let watcher = thread::Builder::new().name("consent-watch".to_owned()).spawn(move || {
            let mut watch = RegistryWatch::open(HANDLE(stop_bits as *mut core::ffi::c_void));
            watch_keys(&mut watch, &mut on_change);
        });
        let watcher = match watcher {
            Ok(watcher) => watcher,
            Err(error) => {
                drop(stop_sender);
                let _ = sentinel.join();
                return Err(error);
            }
        };
        Ok(ConsentWatch { stop_sender: Some(stop_sender), watcher: Some(watcher), sentinel: Some(sentinel) })
    }
}

impl Drop for ConsentWatch {
    fn drop(&mut self) {
        // Ending the sentinel signals its handle, which wakes the watcher.
        drop(self.stop_sender.take());
        finish_watch_by("consent", &mut self.watcher, &mut self.sentinel, Instant::now() + WATCH_STOP_LIMIT);
    }
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::{FIRST_RETRY_MILLISECONDS, KeyWatch, LONGEST_RETRY_MILLISECONDS, Woken, watch_keys};
    use crate::platform::folder_watch::SETTLE_DELAY_MILLISECONDS;

    /// Plays a script of wakes and writes down every call in order; the keys
    /// at `broken` will not arm until `mended` arms have failed, and a store
    /// wake adopts `appearing`.
    struct Script {
        wakes: Vec<Woken>,
        calls: Vec<String>,
        broken: [bool; 3],
        failures_left: u32,
        appearing: [bool; 3],
    }

    impl Script {
        fn new(wakes: Vec<Woken>) -> Script {
            Script { wakes, calls: Vec::new(), broken: [false; 3], failures_left: 0, appearing: [false; 3] }
        }
    }

    impl KeyWatch for Script {
        fn wait(&mut self, milliseconds: u32) -> Woken {
            self.calls.push(format!("wait {milliseconds}"));
            if self.wakes.is_empty() { Woken::Stopped } else { self.wakes.remove(0) }
        }

        fn rearm(&mut self, index: usize) -> bool {
            self.calls.push(format!("rearm {index}"));
            if self.broken[index] && self.failures_left > 0 {
                self.failures_left -= 1;
                return false;
            }
            true
        }

        fn adopt(&mut self) -> [bool; 3] {
            self.calls.push("adopt".to_owned());
            std::mem::take(&mut self.appearing)
        }
    }

    type Heard = Vec<([bool; 3], [bool; 3])>;

    fn run(script: &mut Script) -> Heard {
        let mut heard = Vec::new();
        watch_keys(script, &mut |changed, deaf| heard.push((changed, deaf)));
        heard
    }

    const NONE: [bool; 3] = [false; 3];

    #[test]
    fn the_state_is_read_once_at_the_start() {
        assert_eq!(run(&mut Script::new(Vec::new())), [([true; 3], NONE)]);
    }

    #[test]
    fn a_key_is_armed_again_before_its_change_is_heard() {
        let mut script = Script::new(vec![Woken::Key(1), Woken::Quiet]);
        let heard = run(&mut script);
        let calls = &script.calls;
        let rearm = calls.iter().position(|call| call == "rearm 1").expect("re-armed");
        let settled = calls.iter().position(|call| *call == format!("wait {SETTLE_DELAY_MILLISECONDS}")).expect("settled");
        assert!(rearm < settled, "{calls:?}");
        assert_eq!(heard, [([true; 3], NONE), ([false, true, false], NONE)]);
    }

    #[test]
    fn a_burst_settles_into_one_call_naming_every_key_that_fired() {
        let heard = run(&mut Script::new(vec![Woken::Key(0), Woken::Key(2), Woken::Key(0), Woken::Quiet, Woken::Quiet]));
        assert_eq!(heard, [([true; 3], NONE), ([true, false, true], NONE)]);
        let apart = run(&mut Script::new(vec![Woken::Key(0), Woken::Quiet, Woken::Key(1), Woken::Quiet]));
        assert_eq!(apart, [([true; 3], NONE), ([true, false, false], NONE), ([false, true, false], NONE)]);
        let unsettled = run(&mut Script::new(vec![Woken::Key(2)]));
        assert_eq!(unsettled, [([true; 3], NONE)], "the stop during a burst calls nothing more");
    }

    #[test]
    fn a_key_that_will_not_arm_is_deaf_until_a_retry_arms_it() {
        let mut script = Script::new(vec![Woken::Key(1), Woken::Quiet, Woken::Quiet, Woken::Quiet]);
        script.broken = [false, true, false];
        script.failures_left = 2;
        let heard = run(&mut script);
        let deaf = [false, true, false];
        assert_eq!(heard[1], ([false, true, false], deaf), "the indicator hears it is deaf, never silence");
        assert_eq!(heard[2], ([false, true, false], NONE), "armed again on the second retry, read again");
        assert_eq!(heard.len(), 3);
        let waits: Vec<&String> = script.calls.iter().filter(|call| call.starts_with("wait")).collect();
        assert_eq!(waits[2], &format!("wait {FIRST_RETRY_MILLISECONDS}"));
        assert_eq!(waits[3], &format!("wait {}", FIRST_RETRY_MILLISECONDS * 2), "the backoff doubles");
    }

    #[test]
    fn the_retry_backoff_stops_growing_at_a_minute() {
        let mut script = Script::new([vec![Woken::Key(0), Woken::Quiet], vec![Woken::Quiet; 12]].concat());
        script.broken = [true, false, false];
        script.failures_left = u32::MAX;
        run(&mut script);
        let waits = script.calls.iter().filter_map(|call| call.strip_prefix("wait ")).filter_map(|wait| wait.parse::<u32>().ok());
        let longest = waits.filter(|wait| *wait != u32::MAX).max();
        assert_eq!(longest, Some(LONGEST_RETRY_MILLISECONDS));
    }

    #[test]
    fn a_capability_key_created_later_is_adopted_and_read() {
        let mut script = Script::new(vec![Woken::Store, Woken::Quiet]);
        script.appearing = [false, false, true];
        let heard = run(&mut script);
        assert!(script.calls.contains(&"adopt".to_owned()));
        assert_eq!(heard, [([true; 3], NONE), ([false, false, true], NONE)]);
    }
}
