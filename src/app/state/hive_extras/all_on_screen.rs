//! "Hive all windows on this screen", from the bar's menu: a hive of every
//! window on the bar's screen Hexway can arrange, front first, the one in
//! front leading, at most `MEMBER_CAP` of them. A window that runs as
//! administrator or does not answer is left out, and so is any past the
//! cap; the chip says how many and why. Nothing moves, and the naming
//! popover opens as it does for any new hive.

// -- Crate Imports --
use super::super::AppState;
use super::super::hive_words::SUGGESTED_NAME;
use crate::config::CapturedWindow;
use crate::locale::PluralKey;
use crate::platform::{ForeignWindow, WindowHandle, snapshot_windows};
use crate::ui::copy::{Phrase, SENTENCES};

/// The most windows one hive takes: each is a record and four arrangement
/// keys, and a segment on the hive's plate.
const MEMBER_CAP: usize = 12;

const LEFT_OUT_UNARRANGEABLE: PluralKey<0> = PluralKey::new("hive.line.left_out_unarrangeable", []);
const LEFT_OUT_FULL: PluralKey<1> = PluralKey::new("hive.line.left_out_full", ["most"]);

impl AppState {
    /// Make a hive of the windows on `bar`'s screen.
    pub(in crate::app::state) fn hive_all_on_screen(&mut self, bar: WindowHandle) {
        let Some(screen) = self
            .bars
            .iter()
            .find(|instance| instance.handle == bar)
            .map(|instance| instance.monitor_device_name.clone())
        else {
            return;
        };
        let snapshots = snapshot_windows();
        let order: Vec<ForeignWindow> = snapshots.iter().map(|seen| seen.window).collect();
        let mut entries: Vec<_> = self
            .windows
            .model
            .entries()
            .iter()
            .filter(|entry| self.switchable(entry) && entry.reading.screen.as_deref() == Some(screen.as_str()))
            .cloned()
            .collect();
        entries.sort_by_key(|entry| {
            order
                .iter()
                .position(|window| *window == entry.window())
                .unwrap_or(usize::MAX)
        });
        let (arrangeable, unarrangeable): (Vec<_>, Vec<_>) = entries.into_iter().partition(|entry| {
            !self.windows.refused.contains(&entry.window()) && !entry.reading.flags.hung
        });
        let screens = self.hive_screens();
        let mut windows: Vec<(isize, CapturedWindow)> = arrangeable
            .iter()
            .filter_map(|entry| Some((entry.bits(), self.captured_window(entry, &screens, &snapshots)?)))
            .collect();
        if windows.is_empty() {
            return;
        }
        let past_cap = windows.len().saturating_sub(MEMBER_CAP);
        windows.truncate(MEMBER_CAP);
        let mut notes = Vec::new();
        if !unarrangeable.is_empty() {
            notes.push(Phrase::counted(LEFT_OUT_UNARRANGEABLE, unarrangeable.len()));
        }
        if past_cap > 0 {
            notes.push(Phrase::counted(LEFT_OUT_FULL, past_cap).with("most", MEMBER_CAP.to_string()));
        }
        let also = notes.into_iter().reduce(|first, next| {
            Phrase::new(SENTENCES)
                .with_phrase("first", first)
                .with_phrase("next", next)
        });
        let name = self.catalog().text(SUGGESTED_NAME).to_owned();
        self.make_hive(bar, windows, 0, (name, also));
    }
}
