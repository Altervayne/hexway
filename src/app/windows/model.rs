//! The window model: every window the list tracks, keyed by its handle and a
//! generation, with what was read of it, what app it belongs to once the facts
//! worker says, when it was first seen and last in front, and whether it wants
//! attention. Handles are recycled: a handle seen again under another process
//! is a new window with a new generation, and an outcome naming an old
//! generation is dropped. The model is plain data, fed readings; it never
//! touches a window itself.

// -- Crate Imports --
use super::calls::WindowCalls;
use crate::platform::{ForeignWindow, ProcessFacts, WindowIdentity, WindowReading};

pub(in crate::app) use super::window_entry::{FactsWanted, WindowEntry};

/// The class of a Store app's frame window, and of a File Explorer window.
const FRAME_CLASS: &str = "ApplicationFrameWindow";
const EXPLORER_CLASS: &str = "CabinetWClass";
/// How far up a dialog's owners are followed.
const MOST_OWNERS: usize = 8;

// #########
// # Model #
// #########

/// Every tracked window, in the order first seen.
#[derive(Debug, Default)]
pub(in crate::app) struct WindowModel {
    pub(super) entries: Vec<WindowEntry>,
    next_generation: u32,
    next_serial: u64,
    clock: u64,
    /// The listed window in front, when the foreground is one.
    active: Option<isize>,
}

impl WindowModel {
    pub(in crate::app) fn entries(&self) -> &[WindowEntry] {
        &self.entries
    }

    pub(in crate::app) fn entry(&self, bits: isize) -> Option<&WindowEntry> {
        self.entries.iter().find(|entry| entry.bits() == bits)
    }

    /// The entry for `window` while it is the same window.
    pub(in crate::app) fn entry_of(&self, window: ForeignWindow) -> Option<&WindowEntry> {
        self.entry(window.bits())
            .filter(|entry| entry.window() == window)
    }

    /// The serial the newest window got: every window seen later has a
    /// higher one.
    pub(in crate::app) fn last_serial(&self) -> u64 {
        self.next_serial
    }

    /// The listed window in front, if any.
    pub(in crate::app) fn active(&self) -> Option<&WindowEntry> {
        self.active.and_then(|bits| self.entry(bits))
    }

    /// How many times a window came forward: what `last_active` is counted in.
    pub(in crate::app) fn count(&self) -> u64 {
        self.clock
    }

    /// Take a reading: a new window is added and returned for its facts; a
    /// known one is updated. A handle now owned by another process is a new
    /// window. Returns whether anything shown changed.
    pub(in crate::app) fn take_reading(
        &mut self,
        reading: WindowReading,
        process_of: &mut impl FnMut(u32) -> ProcessFacts,
    ) -> (bool, Option<FactsWanted>) {
        let bits = reading.window.bits();
        if let Some(entry) = self
            .entries
            .iter_mut()
            .find(|entry| entry.bits() == bits && entry.window() == reading.window)
        {
            let changed = entry.reading != reading;
            entry.reading = reading;
            return (changed, None);
        }
        self.entries.retain(|entry| entry.bits() != bits);
        self.next_generation = self.next_generation.wrapping_add(1);
        self.next_serial += 1;
        let wanted = FactsWanted {
            window: reading.window,
            generation: self.next_generation,
            class_name: reading.class_name.clone(),
        };
        self.entries.push(WindowEntry {
            process: process_of(reading.window.process_id()),
            reading,
            generation: self.next_generation,
            serial: self.next_serial,
            identity: None,
            attention: false,
            calls: WindowCalls::default(),
            last_active: 0,
            held: true,
            asked_off: false,
            icon_revision: 0,
        });
        (true, Some(wanted))
    }

    /// The facts to ask again for a Store app's frame whose app is not known
    /// yet: its hosted app may not have been there when it was first read.
    pub(in crate::app) fn unresolved_frame(&self, bits: isize) -> Option<FactsWanted> {
        let entry = self.entry(bits)?;
        let unresolved = entry.reading.class_name == FRAME_CLASS
            && entry.identity.as_ref().is_none_or(|identity| {
                identity.app_user_model_id.is_none() && identity.hosted_image_path.is_none()
            });
        unresolved.then(|| FactsWanted {
            window: entry.window(),
            generation: entry.generation,
            class_name: entry.reading.class_name.clone(),
        })
    }

    /// The facts to ask again for a File Explorer window: its folder changed.
    pub(in crate::app) fn explorer_facts(&self, bits: isize) -> Option<FactsWanted> {
        let entry = self.entry(bits)?;
        (entry.reading.class_name == EXPLORER_CLASS).then(|| FactsWanted {
            window: entry.window(),
            generation: entry.generation,
            class_name: entry.reading.class_name.clone(),
        })
    }

    /// Forget the window with `bits`. Returns whether it was tracked.
    pub(in crate::app) fn remove(&mut self, bits: isize) -> bool {
        let before = self.entries.len();
        self.entries.retain(|entry| entry.bits() != bits);
        if self.active == Some(bits) {
            self.active = None;
        }
        self.entries.len() != before
    }

    /// Bring the model in line with every tracked window: survivors keep their
    /// generation, facts, attention and recency; new windows are added; the
    /// rest leave. Windows not seen before are ordered as their processes
    /// started, so the first reconcile lists apps in the order they opened.
    pub(in crate::app) fn reconcile(
        &mut self,
        readings: Vec<WindowReading>,
        process_of: &mut impl FnMut(u32) -> ProcessFacts,
    ) -> Vec<FactsWanted> {
        self.entries.retain(|entry| {
            readings
                .iter()
                .any(|reading| reading.window == entry.window())
        });
        if self.active.is_some_and(|bits| self.entry(bits).is_none()) {
            self.active = None;
        }
        let mut fresh: Vec<(WindowReading, ProcessFacts)> = Vec::new();
        for reading in readings {
            if self.entry_of(reading.window).is_some() {
                self.take_reading(reading, process_of);
            } else {
                let process = process_of(reading.window.process_id());
                fresh.push((reading, process));
            }
        }
        // Stable: windows of one process keep their z-order.
        fresh.sort_by_key(|(_, process)| process.start_time);
        let mut wanted = Vec::new();
        for (reading, process) in fresh {
            let mut known = Some(process);
            let (_, asked) = self.take_reading(reading, &mut |_| known.take().unwrap_or_default());
            wanted.extend(asked);
        }
        wanted
    }

    /// The facts worker's answer for one window; dropped when the window it
    /// names is gone or its handle now names another.
    pub(in crate::app) fn take_identity(
        &mut self,
        window: ForeignWindow,
        generation: u32,
        identity: WindowIdentity,
    ) -> bool {
        let Some(entry) = self
            .entries
            .iter_mut()
            .find(|entry| entry.window() == window && entry.generation == generation)
        else {
            return false;
        };
        entry.identity = Some(identity);
        entry.held = false;
        true
    }

    /// Show every held window, its app known or not. Returns whether any was
    /// held.
    pub(in crate::app) fn release_held(&mut self) -> bool {
        let mut released = false;
        for entry in self.entries.iter_mut().filter(|entry| entry.held) {
            entry.held = false;
            released = true;
        }
        released
    }

    /// A window of another process came forward: it is the active one if
    /// listed, and its attention ends. Anything else of another process in
    /// front leaves no window active. Hexway's own windows never reach here
    /// (`foreign_foreground`), so this holds the last foreign window in front.
    pub(in crate::app) fn came_forward(&mut self, bits: isize) {
        self.clock += 1;
        let clock = self.clock;
        let mut listed = false;
        if let Some(entry) = self.entries.iter_mut().find(|entry| entry.bits() == bits) {
            entry.last_active = clock;
            entry.attention = false;
            listed = entry.is_listed();
        }
        self.active = listed.then_some(bits);
    }

    /// A window of another process came forward that may be a dialog: one
    /// that is not listed leaves no window active, and counts as its app's
    /// window in front, the first of its owners listed, as `owner_of` tells
    /// them.
    pub(in crate::app) fn came_forward_owned(&mut self, bits: isize, owner_of: impl Fn(isize) -> Option<isize>) {
        self.came_forward(bits);
        let mut at = bits;
        for _ in 0..MOST_OWNERS {
            if let Some(entry) = self.entries.iter_mut().find(|entry| entry.bits() == at && entry.is_listed()) {
                entry.last_active = self.clock;
                return;
            }
            let Some(owner) = owner_of(at) else {
                return;
            };
            at = owner;
        }
    }

    /// A window asked for attention. The active window never shows it.
    pub(in crate::app) fn flashed(&mut self, bits: isize) -> bool {
        let active = self.active;
        match self.entries.iter_mut().find(|entry| entry.bits() == bits) {
            Some(entry) if active != Some(bits) && !entry.attention => {
                entry.attention = true;
                true
            }
            _ => false,
        }
    }

    /// A hung window's ghost stands in for it, or the window for its ghost:
    /// the newcomer takes the other's place in the list, its app, its
    /// attention and when it was last in front, so it keeps its button.
    pub(in crate::app) fn replaced(&mut self, old: isize, new: isize) {
        let Some(old_entry) = self.entry(old).cloned() else {
            return;
        };
        if let Some(entry) = self.entries.iter_mut().find(|entry| entry.bits() == new) {
            entry.serial = old_entry.serial;
            entry.attention = old_entry.attention;
            entry.last_active = entry.last_active.max(old_entry.last_active);
            if entry.identity.is_none() {
                entry.identity = old_entry.identity;
            }
            if entry.process.image_path.is_empty() {
                entry.process = old_entry.process;
            }
        }
    }
}
