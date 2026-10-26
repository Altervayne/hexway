//! Watch in a window's menu: "Watch..." shows, in place of the menu's rows,
//! the choices for a button's only window, or the button's windows to pick
//! one from and then its choices; a watched window offers "Stop watching".
//! A line under the choices says a console's title watch fires once a new
//! title holds, so it is armed after the command starts. Each level has a
//! Back row, and Esc goes back one level before it closes.

// -- Crate Imports --
use super::AppState;
use crate::app::windows::grouping::ListSlot;
use crate::locale::{TemplateKey, TextKey};
use crate::ui::{FlyoutRow, MenuAction};

const WATCH: TextKey = TextKey::new("watch.menu");
const STOP: TextKey = TextKey::new("watch.stop");
const HEADER: TemplateKey<1> = TemplateKey::new("watch.header", ["name"]);
const PICK: TextKey = TextKey::new("watch.pick");
const STOP_TITLE: TemplateKey<1> = TemplateKey::new("watch.stop_title", ["title"]);
const TITLE_NOTE: TextKey = TextKey::new("watch.title_note");
const BACK: TextKey = TextKey::new("watch.back");
const UNTIL_CLOSES: TextKey = TextKey::new("watch.until_closes");
const UNTIL_TITLE: TextKey = TextKey::new("watch.until_title");

/// An action row.
fn action_row(action: MenuAction, label: String, note: Option<String>, separated: bool) -> FlyoutRow {
    FlyoutRow::Action {
        action,
        label,
        note,
        separated,
        confirm: None,
        access: None,
    }
}

impl AppState {
    /// The menu's Watch row for `slot`: "Stop watching" for its only window
    /// while watched, else "Watch...".
    pub(super) fn watch_rows(&self, slot: &ListSlot) -> Vec<FlyoutRow> {
        let (action, label) = match slot.windows.as_slice() {
            [] => return Vec::new(),
            [only] if self.is_watched(*only) => (MenuAction::StopWatching(*only), STOP),
            _ => (MenuAction::Watch, WATCH),
        };
        vec![action_row(action, self.catalog().text(label).to_owned(), None, true)]
    }

    /// "Watch...": the choices for the slot's only window, or its windows to
    /// pick one from.
    pub(super) fn show_watch_choices(&mut self, slot: &ListSlot) {
        let rows = match slot.windows.as_slice() {
            [] => return,
            [only] => self.watch_choice_rows(*only),
            windows => self.watch_pick_rows(windows),
        };
        self.show_watch_rows(rows);
    }

    /// The choices for the window `bits`, picked from the slot's windows.
    pub(super) fn show_watch_window(&mut self, slot: &ListSlot, bits: isize) {
        if slot.windows.contains(&bits) {
            let rows = self.watch_choice_rows(bits);
            self.show_watch_rows(rows);
        }
    }

    /// Back a level, from the choices or the windows.
    pub(super) fn watch_back(&mut self) {
        if let Some(flyout) = self.flyout.flyout.as_mut() {
            flyout.go_back();
        }
        self.place_and_draw_flyout();
    }

    fn show_watch_rows(&mut self, rows: Vec<FlyoutRow>) {
        if let Some(flyout) = self.flyout.flyout.as_mut() {
            flyout.show_rows(rows);
        }
        self.place_and_draw_flyout();
    }

    /// The window's title, as the list holds it.
    pub(super) fn listed_title(&self, bits: isize) -> String {
        self.windows
            .model
            .entry(bits)
            .map(|entry| entry.reading.title.clone())
            .unwrap_or_default()
    }

    fn back_row(&self) -> FlyoutRow {
        action_row(MenuAction::WatchBack, self.catalog().text(BACK).to_owned(), None, true)
    }

    /// A button's windows to watch one of; a watched one offers to stop.
    fn watch_pick_rows(&self, windows: &[isize]) -> Vec<FlyoutRow> {
        let catalog = self.catalog();
        let mut rows = vec![FlyoutRow::Heading {
            text: catalog.text(PICK).to_owned(),
            detail: String::new(),
        }];
        rows.extend(windows.iter().map(|bits| {
            let title = self.listed_title(*bits);
            if self.is_watched(*bits) {
                action_row(MenuAction::StopWatching(*bits), catalog.fill(STOP_TITLE, [&title]), None, false)
            } else {
                action_row(MenuAction::WatchWindow(*bits), title, None, false)
            }
        }));
        rows.push(self.back_row());
        rows
    }

    /// The choices for the window `bits`: what to watch it for, or stop.
    fn watch_choice_rows(&self, bits: isize) -> Vec<FlyoutRow> {
        let catalog = self.catalog();
        let choice = |action, key| action_row(action, catalog.text(key).to_owned(), None, false);
        let mut rows = vec![FlyoutRow::Heading {
            text: catalog.fill(HEADER, [&self.listed_title(bits)]),
            detail: String::new(),
        }];
        if self.is_watched(bits) {
            rows.push(choice(MenuAction::StopWatching(bits), STOP));
        } else {
            rows.push(choice(MenuAction::WatchUntilCloses(bits), UNTIL_CLOSES));
            rows.push(choice(MenuAction::WatchUntilTitle(bits), UNTIL_TITLE));
            rows.push(FlyoutRow::Note {
                text: catalog.text(TITLE_NOTE).to_owned(),
            });
        }
        rows.push(self.back_row());
        rows
    }
}
