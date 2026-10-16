//! What apps asked the taskbar about their windows, followed on the window
//! model: a window asked off the taskbar is left off every list (no button,
//! no preview, no running mark in Start), and the windows marked fullscreen
//! are named for the bars' step aside. A mark belongs to a window only by
//! its handle bits and process, as a badge does, so none passes to a new
//! window behind recycled bits. As on Windows' taskbar, a request to leave a
//! window off lasts until the window is hidden and shown again: a window
//! left off that leaves the model (hidden) comes back listed, unless its app
//! asks again after, which the request's number tells.

// -- Crate Imports --
use super::badge_rules::is_entry;
use super::model::{WindowEntry, WindowModel};
use crate::tray::WindowMark;

/// A window by its handle bits and process id, and a request's number.
type Asked = (isize, u32, u64);

/// What following the requests to leave windows off remembers: the windows
/// left off at the last follow, and the windows hidden since, each with the
/// number of the request it had then.
#[derive(Debug, Default)]
pub(in crate::app) struct AskedOffMemory {
    held: Vec<Asked>,
    hidden: Vec<Asked>,
}

/// Whether `marks` hold `entry` as `marked` says.
fn marked(entry: &WindowEntry, marks: &[WindowMark], wanted: impl Fn(&WindowMark) -> bool) -> bool {
    marks.iter().any(|mark| wanted(mark) && is_entry(entry, mark.window, mark.process))
}

impl WindowModel {
    /// Leave off the lists every window `marks` holds as asked off, but a
    /// window hidden and shown again since the request it was left off by.
    /// Returns whether any window changed.
    pub(in crate::app) fn follow_asked_off(&mut self, marks: &[WindowMark], memory: &mut AskedOffMemory) -> bool {
        let entries = &self.entries;
        let gone = |(bits, process, _): &Asked| !entries.iter().any(|entry| entry.bits() == *bits && entry.window().process_id() == *process);
        let hidden: Vec<Asked> = memory.held.iter().copied().filter(gone).collect();
        for (bits, process, asked) in hidden {
            memory.hidden.retain(|(held, of, _)| (*held, *of) != (bits, process));
            memory.hidden.push((bits, process, asked));
        }
        let asked_of = |entry: &WindowEntry| {
            marks.iter().find(|mark| mark.asked_off && is_entry(entry, mark.window, mark.process)).map(|mark| mark.asked)
        };
        let mut changed = false;
        let mut held = Vec::new();
        for entry in &mut self.entries {
            let key = (entry.bits(), entry.window().process_id());
            let shown_again = |asked: u64| memory.hidden.iter().any(|(bits, process, before)| (*bits, *process) == key && *before >= asked);
            let asked = asked_of(entry).filter(|asked| !shown_again(*asked));
            if let Some(asked) = asked {
                held.push((key.0, key.1, asked));
            }
            changed |= std::mem::replace(&mut entry.asked_off, asked.is_some()) != asked.is_some();
        }
        memory.held = held;
        let still_asked = |(bits, process, _): &Asked| marks.iter().any(|mark| mark.asked_off && mark.window == *bits && mark.process.id == *process);
        memory.hidden.retain(still_asked);
        changed
    }
}

/// The handle bits of the windows of `entries` that `marks` mark fullscreen.
pub(in crate::app) fn marked_fullscreen(entries: &[WindowEntry], marks: &[WindowMark]) -> Vec<isize> {
    entries
        .iter()
        .filter(|entry| marked(entry, marks, |mark| mark.fullscreen))
        .map(WindowEntry::bits)
        .collect()
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::{AskedOffMemory, marked_fullscreen};
    use crate::app::windows::model::WindowModel;
    use crate::platform::{ForeignWindow, ProcessFacts, WindowFlags, WindowReading};
    use crate::tray::{ProcessStamp, WindowMark};

    fn reading(bits: isize, process: u32) -> WindowReading {
        WindowReading {
            window: ForeignWindow::for_test(bits, process),
            cloaked: false,
            title: String::new(),
            class_name: String::new(),
            flags: WindowFlags::default(),
            screen: None,
        }
    }

    fn facts(_: u32) -> ProcessFacts {
        ProcessFacts { image_path: String::new(), start_time: 0 }
    }

    fn model_of(windows: &[(isize, u32)]) -> WindowModel {
        let mut model = WindowModel::default();
        for (bits, process) in windows {
            model.take_reading(reading(*bits, *process), &mut facts);
        }
        model
    }

    fn mark(window: isize, process: u32, asked_off: bool, fullscreen: bool) -> WindowMark {
        WindowMark { window, process: ProcessStamp { id: process, started: 7 }, asked_off, fullscreen, asked: 1 }
    }

    fn listed(model: &WindowModel) -> Vec<isize> {
        model.entries().iter().filter(|entry| entry.is_listed()).map(|entry| entry.bits()).collect()
    }

    #[test]
    fn a_window_asked_off_is_unlisted_until_its_mark_goes() {
        let mut model = model_of(&[(0x100, 10), (0x200, 20)]);
        let mut memory = AskedOffMemory::default();
        assert!(model.follow_asked_off(&[mark(0x100, 10, true, false)], &mut memory));
        assert_eq!(listed(&model), [0x200]);
        assert!(!model.follow_asked_off(&[mark(0x100, 10, true, false)], &mut memory), "nothing new");
        assert!(model.follow_asked_off(&[], &mut memory));
        assert_eq!(listed(&model), [0x100, 0x200]);
        assert!(!model.follow_asked_off(&[mark(0x100, 11, true, false)], &mut memory), "another process behind the same bits");
        assert!(!model.follow_asked_off(&[mark(0x100, 10, false, true)], &mut memory), "fullscreen alone leaves it listed");
    }

    #[test]
    fn a_window_shown_again_comes_back_until_its_app_asks_again() {
        let mut model = model_of(&[(0x100, 10)]);
        let mut memory = AskedOffMemory::default();
        let asked = |number: u64| WindowMark { asked: number, ..mark(0x100, 10, true, false) };
        model.follow_asked_off(&[asked(1)], &mut memory);
        assert!(listed(&model).is_empty(), "left off");
        assert!(model.remove(0x100), "hidden");
        model.follow_asked_off(&[asked(1)], &mut memory);
        model.take_reading(reading(0x100, 10), &mut facts);
        model.follow_asked_off(&[asked(1)], &mut memory);
        assert_eq!(listed(&model), [0x100], "shown again: back on the list, as Explorer puts its button back");
        model.follow_asked_off(&[asked(2)], &mut memory);
        assert!(listed(&model).is_empty(), "the app asked again after the show");
        model.follow_asked_off(&[asked(2)], &mut memory);
        assert!(listed(&model).is_empty(), "and it holds");
        model.follow_asked_off(&[], &mut memory);
        assert_eq!(listed(&model), [0x100], "added back");
        model.follow_asked_off(&[asked(3)], &mut memory);
        assert!(listed(&model).is_empty(), "a request after an add holds, the old hide forgotten");
    }

    #[test]
    fn the_windows_marked_fullscreen_are_named_by_their_bits() {
        let model = model_of(&[(0x100, 10), (0x200, 20)]);
        let marks = [mark(0x100, 10, false, true), mark(0x200, 20, true, false), mark(0x300, 30, false, true)];
        assert_eq!(marked_fullscreen(model.entries(), &marks), [0x100]);
    }
}
