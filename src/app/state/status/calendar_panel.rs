//! The calendar in the status window: opened from a bar's clock, fed the
//! moment, the agenda and the world clocks, and fed again on each minute,
//! or each second while its header shows seconds. Opening it reads the
//! calendar files when any is set.

// -- Crate Imports --
use super::super::AppState;
use super::super::calendar::local_moment;
use super::StatusKind;
use crate::platform::{ForeignWindow, WindowHandle};
use crate::ui::{CalendarNow, CalendarPanel, StartAnchor, StatusPanel};

impl AppState {
    /// Open the calendar from the clock of `bar`, anchored at `anchor`, the
    /// focus to go back to `return_to` when it closes.
    pub(in crate::app::state) fn open_calendar(
        &mut self,
        bar: WindowHandle,
        anchor: StartAnchor,
        return_to: Option<ForeignWindow>,
        in_place: bool,
    ) {
        let Some((now, _)) = local_moment() else {
            return;
        };
        if self.settings.effective.calendar_agenda {
            self.request_agenda();
        }
        let feed = self.calendar_feed(now);
        let style = self.settings.effective.look.start_style;
        let panel = StatusPanel::Calendar(Box::new(CalendarPanel::new(feed, self.catalog(), style)));
        self.show_status_panel((bar, StatusKind::Calendar), panel, anchor, return_to, in_place);
    }

    /// The agenda, the region or the world clocks changed: an open calendar
    /// takes them.
    pub(in crate::app::state) fn refresh_status_panel(&mut self) {
        if !self.status_flyout.visible {
            return;
        }
        let Some(StatusPanel::Calendar(panel)) = self.status_flyout.panel.as_ref() else {
            return;
        };
        let now = local_moment().map_or(panel.now(), |(now, _)| now);
        let feed = self.calendar_feed(now);
        if let Some(StatusPanel::Calendar(panel)) = self.status_flyout.panel.as_mut() {
            panel.set_feed(feed);
        }
        self.place_and_draw_status();
    }

    /// The clock ticked: an open calendar repaints when what it shows moved,
    /// a minute, or a second while its header shows seconds.
    pub(in crate::app::state) fn tick_status_panel(&mut self, now: CalendarNow) {
        let Some(StatusPanel::Calendar(panel)) = self.status_flyout.panel.as_ref().filter(|_| self.status_flyout.visible) else {
            return;
        };
        let shown = panel.now();
        let seconds = self.settings.effective.look.start_style == crate::config::BarStyle::Console;
        let moved = if seconds {
            shown != now
        } else {
            shown.today != now.today || shown.second / 60 != now.second / 60
        };
        if moved {
            self.refresh_status_panel();
        }
    }
}
