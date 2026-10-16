//! The taskbar's requests about a window, as the taskbar list hands them
//! over: `DeleteTab` and `AddTab` come as the shell hook's window-destroyed
//! and window-created notices on the tray window (the window in `lParam`),
//! `MarkFullscreenWindow` as `WM_USER + 60` with on or off in `wParam`. A
//! window asked off the taskbar shows on none of Hexway's lists; one marked
//! fullscreen steps the bars of its screen aside while it is in front. A
//! window is named by its handle bits and its process's stamp, so a mark
//! never passes to a new window behind recycled bits. Each request to leave
//! a window off takes the next number of one counter, so the window list
//! tells a request made again, after the window was shown again, from the
//! one before. Memory only.

// -- Crate Imports --
use super::admission::Refusal;
use super::identity::{ProcessStamp, handle_bits};

/// `MarkFullscreenWindow`: `wParam` 1 on, 0 off; `lParam` the window.
pub(crate) const FULLSCREEN_MARK_MESSAGE: u32 = 0x0400 + 60;
/// The shell hook's codes the taskbar list sends for `AddTab` and
/// `DeleteTab`.
const TAB_ADDED: usize = 1;
const TAB_DELETED: usize = 2;
/// The most windows with a mark held.
pub(crate) const MOST_MARKED: usize = 256;

/// What an app asked of the taskbar for one of its windows.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum MarkRequest {
    /// Left off the taskbar, or back on it.
    AskedOff(bool),
    /// Treated as fullscreen, or no longer.
    Fullscreen(bool),
}

/// One window's marks.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct WindowMark {
    pub(crate) window: isize,
    pub(crate) process: ProcessStamp,
    pub(crate) asked_off: bool,
    pub(crate) fullscreen: bool,
    /// The number the newest request to leave it off took, from one
    /// counter: an app asks again after each time the window is shown.
    pub(crate) asked: u64,
}

/// The request a shell hook notice on the tray window carries, by its code
/// and window; `None` for any other code or no window.
pub(crate) fn tab_request(code: usize, window: isize) -> Option<(isize, MarkRequest)> {
    let request = match code {
        TAB_ADDED => MarkRequest::AskedOff(false),
        TAB_DELETED => MarkRequest::AskedOff(true),
        _ => return None,
    };
    (window != 0).then(|| (handle_bits(window as u32), request))
}

/// The request a `FULLSCREEN_MARK_MESSAGE` carries; `None` for a value
/// other than on or off, or no window.
pub(crate) fn fullscreen_request(on: usize, window: isize) -> Option<(isize, MarkRequest)> {
    let on = match on {
        0 => false,
        1 => true,
        _ => return None,
    };
    (window != 0).then(|| (handle_bits(window as u32), MarkRequest::Fullscreen(on)))
}

/// Every window's marks, a window with neither removed at once.
#[derive(Default)]
pub(crate) struct WindowMarks {
    marks: Vec<WindowMark>,
    asked: u64,
    changed: bool,
}

impl WindowMarks {
    pub(crate) fn marks(&self) -> &[WindowMark] {
        &self.marks
    }

    /// Whether anything changed since the last take, leaving no.
    pub(crate) fn take_changed(&mut self) -> bool {
        std::mem::take(&mut self.changed)
    }

    /// The marked windows.
    pub(crate) fn windows(&self) -> Vec<isize> {
        self.marks.iter().map(|mark| mark.window).collect()
    }

    /// Forget every mark: the role was given back.
    pub(crate) fn clear(&mut self) {
        self.changed |= !self.marks.is_empty();
        self.marks.clear();
    }

    /// Remove every mark whose window is gone or of another process now.
    pub(crate) fn prune(&mut self, owner_of: &dyn Fn(isize) -> Option<ProcessStamp>) {
        let before = self.marks.len();
        self.marks.retain(|mark| owner_of(mark.window) == Some(mark.process));
        self.changed |= self.marks.len() != before;
    }

    /// Take `request` for `window`.
    pub(crate) fn note(&mut self, window: isize, request: MarkRequest, owner_of: &dyn Fn(isize) -> Option<ProcessStamp>) -> Result<(), Refusal> {
        let stamp = owner_of(window).ok_or(Refusal::BadgeWindow)?;
        let held = self.marks.iter().position(|mark| mark.window == window && mark.process == stamp);
        let fresh = WindowMark { window, process: stamp, asked_off: false, fullscreen: false, asked: 0 };
        let mut mark = held.map_or(fresh, |index| self.marks[index]);
        match request {
            MarkRequest::AskedOff(true) => {
                self.asked += 1;
                (mark.asked_off, mark.asked) = (true, self.asked);
            }
            MarkRequest::AskedOff(false) => mark.asked_off = false,
            MarkRequest::Fullscreen(on) => mark.fullscreen = on,
        }
        let marked = mark.asked_off || mark.fullscreen;
        match held {
            Some(index) if marked => self.changed |= std::mem::replace(&mut self.marks[index], mark) != mark,
            Some(index) => {
                self.marks.remove(index);
                self.changed = true;
            }
            None if marked => {
                self.marks.retain(|old| old.window != window);
                self.prune(owner_of);
                if self.marks.len() >= MOST_MARKED {
                    return Err(Refusal::Flood);
                }
                self.marks.push(mark);
                self.changed = true;
            }
            None => {}
        }
        Ok(())
    }
}
