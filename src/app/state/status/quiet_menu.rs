//! The Notifications element's menu and the acts on Quiet mode and Focus:
//! "Quiet mode..." shows its lengths, or turns it off while it is on;
//! "Start a focus session..." shows 25, 50 and 90 minutes, or ends the one
//! under way; "Notification settings" opens Windows' own page. Each level
//! has a Back row. Every act is the person's, so it is kept in `state.ini`
//! at once; Quiet mode's shortcut turns it on for an hour, or off, and
//! Start's focus result starts the length chosen last, or ends it.

// -- Crate Imports --
use super::super::AppState;
use super::quiet_side::now_utc;
use crate::app::quiet::QuietChoice;
use crate::app::quiet::tomorrow_at;
use crate::calendar::ZoneProvider;
use crate::config::FOCUS_LENGTHS;
use crate::platform::{LaunchRequest, WindowsZones};
use crate::ui::copy::{
    FOCUS, FOCUS_END, FOCUS_FOR, FOCUS_MENU, MENU_BACK, NOTIFICATION_SETTINGS, OPENS_SETTINGS, QUIET_FOR_HALF_HOUR,
    QUIET_FOR_HOUR, QUIET_MENU, QUIET_MODE, QUIET_TURN_OFF, QUIET_UNTIL_TOMORROW, QUIET_UNTIL_TURNED_OFF, clock_time,
};
use crate::ui::{FlyoutRow, MenuAction};

/// Windows' notifications page.
const NOTIFICATIONS_PAGE: &str = "ms-settings:notifications";

fn action_row(action: MenuAction, label: String, note: Option<String>, separated: bool) -> FlyoutRow {
    FlyoutRow::Action { action, label, note, separated, confirm: None, access: None }
}

impl AppState {
    /// The rows the Notifications element puts first in its bar's menu.
    pub(super) fn bell_menu_rows(&self) -> Vec<FlyoutRow> {
        let catalog = self.catalog();
        let now = now_utc();
        let state = &self.status.quiet.state;
        let quiet = if state.quiet_on(now) { (MenuAction::QuietOff, QUIET_TURN_OFF) } else { (MenuAction::QuietChoices, QUIET_MENU) };
        let focus = if state.focus_on(now) { (MenuAction::FocusEnd, FOCUS_END) } else { (MenuAction::FocusChoices, FOCUS_MENU) };
        vec![
            action_row(quiet.0, catalog.text(quiet.1).to_owned(), None, false),
            action_row(focus.0, catalog.text(focus.1).to_owned(), None, false),
            action_row(
                MenuAction::NotificationSettings,
                catalog.text(NOTIFICATION_SETTINGS).to_owned(),
                Some(catalog.text(OPENS_SETTINGS).to_owned()),
                true,
            ),
        ]
    }

    /// Quiet mode's lengths, in `QuietChoice` order, under its heading.
    fn quiet_choice_rows(&self) -> Vec<FlyoutRow> {
        let catalog = self.catalog();
        let local = WindowsZones.local();
        let tomorrow = tomorrow_at(now_utc(), crate::app::quiet::TOMORROW_HOUR, local.as_ref());
        let time = clock_time(super::quiet_side::local_clock(tomorrow));
        let mut rows = vec![FlyoutRow::Heading { text: catalog.text(QUIET_MODE).to_owned(), detail: String::new() }];
        for (index, choice) in QuietChoice::ALL.into_iter().enumerate() {
            let label = match choice {
                QuietChoice::HalfHour => catalog.text(QUIET_FOR_HALF_HOUR).to_owned(),
                QuietChoice::Hour => catalog.text(QUIET_FOR_HOUR).to_owned(),
                QuietChoice::UntilTomorrow => catalog.fill(QUIET_UNTIL_TOMORROW, [&time]),
                QuietChoice::UntilOff => catalog.text(QUIET_UNTIL_TURNED_OFF).to_owned(),
            };
            rows.push(action_row(MenuAction::QuietFor(index as u8), label, None, false));
        }
        rows.push(action_row(MenuAction::LevelBack, catalog.text(MENU_BACK).to_owned(), None, true));
        rows
    }

    /// Focus's lengths, the one chosen last first, under its heading.
    fn focus_choice_rows(&self) -> Vec<FlyoutRow> {
        let catalog = self.catalog();
        let last = self.status.quiet.state.focus_minutes();
        let mut lengths = vec![last];
        lengths.extend(FOCUS_LENGTHS.into_iter().filter(|minutes| *minutes != last));
        let mut rows = vec![FlyoutRow::Heading { text: catalog.text(FOCUS).to_owned(), detail: String::new() }];
        rows.extend(lengths.into_iter().map(|minutes| {
            action_row(MenuAction::FocusFor(minutes), catalog.fill(FOCUS_FOR, [&minutes.to_string()]), None, false)
        }));
        rows.push(action_row(MenuAction::LevelBack, catalog.text(MENU_BACK).to_owned(), None, true));
        rows
    }

    /// Run a row of the Notifications element's menu. Returns whether it
    /// was one.
    pub(in crate::app::state) fn run_quiet_menu_choice(&mut self, choice: MenuAction) -> bool {
        let level = match choice {
            MenuAction::QuietChoices => Some(self.quiet_choice_rows()),
            MenuAction::FocusChoices => Some(self.focus_choice_rows()),
            _ => None,
        };
        if let Some(rows) = level {
            if let Some(flyout) = self.flyout.flyout.as_mut() {
                flyout.show_rows(rows);
            }
            self.place_and_draw_flyout();
            return true;
        }
        if choice == MenuAction::LevelBack {
            if let Some(flyout) = self.flyout.flyout.as_mut() {
                flyout.go_back();
            }
            self.place_and_draw_flyout();
            return true;
        }
        let now = now_utc();
        let state = &mut self.status.quiet.state;
        match choice {
            MenuAction::QuietFor(index) => match QuietChoice::ALL.get(usize::from(index)) {
                Some(quiet) => state.quiet_for(*quiet, now, WindowsZones.local().as_ref()),
                None => return true,
            },
            MenuAction::QuietOff => state.quiet_off(),
            MenuAction::FocusFor(minutes) => state.start_focus(minutes, now),
            MenuAction::FocusEnd => state.end_focus(),
            MenuAction::NotificationSettings => {
                self.close_flyout(false);
                self.request_launch("Notification settings", LaunchRequest::open(NOTIFICATIONS_PAGE));
                return true;
            }
            _ => return false,
        }
        self.close_flyout(false);
        self.after_quiet_act();
        true
    }

    /// Quiet mode's shortcut: an hour of Quiet mode, or off while it is on.
    pub(in crate::app::state) fn toggle_quiet(&mut self) {
        let now = now_utc();
        let state = &mut self.status.quiet.state;
        if state.quiet_on(now) {
            state.quiet_off();
        } else {
            state.quiet_for(QuietChoice::Hour, now, WindowsZones.local().as_ref());
        }
        self.after_quiet_act();
    }

    /// Start's focus result: a session of the length chosen last, or the end
    /// of the one under way.
    pub(in crate::app::state) fn toggle_focus(&mut self) {
        let now = now_utc();
        let state = &mut self.status.quiet.state;
        if state.focus_on(now) {
            state.end_focus();
        } else {
            let minutes = state.focus_minutes();
            state.start_focus(minutes, now);
        }
        self.after_quiet_act();
    }

    /// The person changed Quiet mode or Focus: keep it, and show it.
    fn after_quiet_act(&mut self) {
        self.save_quiet_state();
        self.follow_quiet();
    }
}
