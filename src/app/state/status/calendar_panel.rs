//! The calendar in the status window: opened from a bar's clock, fed the
//! moment, the agenda and the world clocks, and fed again on each minute,
//! or each second while its header shows seconds. Opening it reads the
//! calendar files when any is set.

// -- Crate Imports --
use super::super::AppState;
use super::super::calendar::{local_moment, panel_shows_seconds};
use super::StatusKind;
use crate::config::EffectiveLook;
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
        if clock_moved(&self.settings.effective.look, panel.now(), now) {
            self.refresh_status_panel();
        }
    }
}

/// Whether the clock moved what a panel under `look` shows: a second while
/// its header shows seconds, else a minute or the day.
fn clock_moved(look: &EffectiveLook, shown: CalendarNow, now: CalendarNow) -> bool {
    if panel_shows_seconds(look) {
        shown != now
    } else {
        shown.today != now.today || shown.second / 60 != now.second / 60
    }
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::clock_moved;
    use crate::calendar::CivilDate;
    use crate::config::{EffectiveLook, ThemeRules, resolve, store_from_text};
    use crate::ui::CalendarNow;

    fn look_of(text: &str) -> EffectiveLook {
        let layer = store_from_text(text).look().clone();
        resolve(&layer, &Default::default(), &[], ThemeRules::UNCHECKED).settings.look
    }

    #[test]
    fn a_header_with_seconds_repaints_each_second_and_one_without_each_minute() {
        let at = |day, second| CalendarNow { today: CivilDate::new(2026, 10, day).expect("a date"), second };
        let (shown, next_second, next_minute, next_day) = (at(5, 600), at(5, 601), at(5, 660), at(6, 600));
        let console = look_of("[look]\nstart_style = console\n");
        let seconds = look_of("[look]\nstart_style = premium\n[clock]\nseconds = yes\n");
        let minutes = look_of("[look]\nstart_style = premium\n[clock]\nseconds = no\n");
        for look in [&console, &seconds] {
            assert!(clock_moved(look, shown, next_second), "seconds on: every second");
            assert!(!clock_moved(look, shown, shown));
        }
        assert!(!clock_moved(&minutes, shown, next_second), "seconds off: not within the minute");
        assert!(clock_moved(&minutes, shown, next_minute));
        assert!(clock_moved(&minutes, shown, next_day));
    }
}
