//! The app's side of a paste from the clipboard history (`paste`): the real
//! desktop, the timer and the clipboard's answers.

// -- Std Imports --
use std::time::{Duration, Instant};

// -- Crate Imports --
use super::super::AppState;
use super::super::timers::tool_timers::CLIPBOARD_PASTE_TIMER;
use super::moment;
use super::paste_words::paste_line;
use super::paste::{Desk, PasteEnd, PasteReport, PasteTarget};
use super::watch_host::Watching;
use crate::platform::{
    ClipboardWatch, ForeignWindow, Foreground, PasteRefused, WatchRules, accepts_messages, clipboard_sequence, foreground,
    press_paste, return_focus, win_key_held,
};

/// The time between two looks at whether the keys may go.
const LOOK_EVERY: Duration = Duration::from_millis(16);
/// How long the run chip says how a paste ended.
pub(super) const LINE_SHOWN: Duration = Duration::from_secs(8);

/// The desktop of the person signed in.
struct RealDesk;

impl Desk for RealDesk {
    fn front(&self) -> Foreground {
        foreground()
    }

    fn is_alive(&self, window: ForeignWindow) -> bool {
        window.is_alive()
    }

    fn win_held(&self) -> bool {
        win_key_held()
    }

    fn sequence(&self) -> u32 {
        clipboard_sequence()
    }

    fn hand_back(&self, window: ForeignWindow) {
        return_focus(window);
    }

    fn press(&self, window: ForeignWindow) -> Result<(), PasteRefused> {
        press_paste(window)
    }
}

impl AppState {
    /// Note `window`, the one in front before Hexway took the focus, for the
    /// item picked next to be pasted there.
    pub(super) fn remember_paste_target(&mut self, window: Option<ForeignWindow>) {
        self.hexboard.paste_target = window.map(|window| PasteTarget { window, elevated: !accepts_messages(window) });
    }

    /// Put the item `id` on the clipboard, or its text alone when `plain`, and
    /// paste it into the window remembered. To be called while Hexway still
    /// has the focus, or Windows may not give it back.
    pub(super) fn paste_history_item(&mut self, id: u64, plain: bool) {
        if let Err(report) = self.hexboard.begin_paste(id, plain, &RealDesk, Instant::now()) {
            return self.end_paste(&report);
        }
        if let Err(error) = self.host.handle().start_interval_timer(CLIPBOARD_PASTE_TIMER, LOOK_EVERY) {
            eprintln!("hexway: a paste from the clipboard history goes on its answers alone, its timer refused: {error}");
        }
    }

    /// Hand an item just unsealed to the clipboard's thread.
    pub(super) fn write_unsealed(&mut self) {
        let poster = self.host.handle().worker_poster();
        self.hexboard.order_write(|| {
            let recording_nothing = WatchRules { paused: true, ..WatchRules::default() };
            Ok(Box::new(ClipboardWatch::start(recording_nothing, poster)?) as Box<dyn Watching>)
        });
    }

    /// The clipboard's thread wrote an item, or could not.
    pub(in crate::app::state) fn on_clipboard_written(&mut self) {
        self.hexboard.take_written(moment());
        self.step_paste();
    }

    pub(in crate::app::state) fn on_clipboard_paste_timer(&mut self) {
        self.step_paste();
        if self.hexboard.paste.is_none() {
            self.host.handle().stop_timer(CLIPBOARD_PASTE_TIMER);
        }
    }

    fn step_paste(&mut self) {
        if let Some(report) = self.hexboard.step_paste(&RealDesk, Instant::now()) {
            self.end_paste(&report);
        }
    }

    /// Say why a paste did not go as asked, on the run chip and in the error
    /// stream.
    fn end_paste(&mut self, report: &PasteReport) {
        match &report.end {
            PasteEnd::Pasted => {}
            PasteEnd::Copied(reason) => eprintln!("hexway: an item of the clipboard history is copied, not pasted: {reason:?}"),
            PasteEnd::NotWritten(reason) => eprintln!("hexway: an item of the clipboard history is not copied: {reason}"),
        }
        if report.skipped > 0 {
            eprintln!("hexway: {} files of that item are gone, and left out", report.skipped);
        }
        if let Some((line, failed)) = paste_line(report) {
            match failed {
                true => self.runs.runner.note_failed_line(line, None, LINE_SHOWN, Instant::now()),
                false => self.runs.runner.note_line(line, None, LINE_SHOWN, Instant::now()),
            }
            self.after_runner_input(Vec::new());
        }
    }
}
