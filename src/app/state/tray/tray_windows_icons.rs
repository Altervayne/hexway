//! Windows' own tray icons Hexway shows its own of, on the UI side: the name
//! every list and line gives a tray icon (a fixed one for these five, never
//! their tooltip), the Tray page's lines (off, brought back, or brought back
//! while Windows shows none), and the way back to an icon's default place,
//! which removes its record as one step of the bar's history, with Undo.

// -- Crate Imports --
use super::super::AppState;
use super::cell_id;
use super::tray_view::{identity_of, windows_duplicate};
use crate::config::{TrayIconRecord, TrayIdentity, TrayPlace, TraySlot, tray_default_operations, tray_record_for};
use crate::locale::{Catalog, TemplateKey, TextKey};
use crate::tray::{LiveIconKey, WindowsIcon, windows_icon};
use crate::ui::copy::{
    Phrase, ShownText, TRAY_MOVED_DEFAULT, TRAY_MOVED_TO_BAR, TRAY_MOVED_TO_HIDDEN, tray_icon_name, windows_icon_name,
};
use crate::ui::{TrayLine, WindowsTrayLine};

/// The step giving an icon back its default place makes in the bar's history.
const STEP_TRAY_DEFAULT: TextKey = TextKey::new("settings.step.tray_default");

/// The name the icon of `key` goes by: one of Windows' own by its fixed
/// name, any other by its tooltip's first line.
pub(super) fn icon_label(key: LiveIconKey, tip: &[ShownText], catalog: &Catalog) -> String {
    match key {
        LiveIconKey::Guid(guid) => windows_icon(guid).map(|icon| catalog.text(windows_icon_name(icon)).to_owned()),
        LiveIconKey::Window { .. } => None,
    }
    .unwrap_or_else(|| tray_icon_name(tip))
}

/// Whether one of Windows' own icons is brought back: a duplicate of
/// Hexway's own with a record of the person's.
fn brought_back(duplicate: bool, recorded: bool) -> bool {
    duplicate && recorded
}

/// Windows' own icons Hexway shows its own of that the person brought back
/// and Windows shows none of now, each with whether its record puts it on
/// the bar; none beside the Windows taskbar, where Windows shows them all.
fn windows_absent_lines(records: &[TrayIconRecord], live: &[LiveIconKey], role_held: bool) -> Vec<(WindowsIcon, bool)> {
    if !role_held {
        return Vec::new();
    }
    WindowsIcon::ALL
        .into_iter()
        .filter(|icon| !live.contains(&LiveIconKey::Guid(icon.guid())))
        .filter_map(|icon| {
            let identity = TrayIdentity { slot: TraySlot::Guid(icon.guid()), app: None };
            tray_record_for(records, &identity).map(|record| (icon, record.place == Some(TrayPlace::Bar)))
        })
        .collect()
}

/// The chip's line once an icon's record went: where a second record now
/// puts it, else back to its default, off.
fn default_line(lands: Option<TrayPlace>) -> TemplateKey<1> {
    match lands {
        Some(TrayPlace::Bar) => TRAY_MOVED_TO_BAR,
        Some(TrayPlace::Hidden) => TRAY_MOVED_TO_HIDDEN,
        None => TRAY_MOVED_DEFAULT,
    }
}

/// The Windows icon whose id while it lives would be `id`.
fn windows_icon_of(id: u64) -> Option<WindowsIcon> {
    WindowsIcon::ALL.into_iter().find(|icon| cell_id(LiveIconKey::Guid(icon.guid())) == id)
}

impl AppState {
    /// The name the tray icon `id` goes by in a line, a list or a result.
    pub(in crate::app::state) fn tray_icon_label(&self, id: u64) -> String {
        match self.tray.live.icons.iter().find(|icon| cell_id(icon.key) == id) {
            Some(icon) => icon_label(icon.key, &icon.tip, self.catalog()),
            None => windows_icon_of(id).map(|icon| self.catalog().text(windows_icon_name(icon)).to_owned()).unwrap_or_default(),
        }
    }

    /// Whether the icon `id` is one of Windows' own Hexway shows its own of
    /// that the person brought back: its record shows it.
    pub(super) fn tray_brought_back(&self, id: u64) -> bool {
        let Some(icon) = self.tray.live.icons.iter().find(|icon| cell_id(icon.key) == id) else {
            return false;
        };
        let recorded = tray_record_for(self.settings.session.store().tray_icons(), &identity_of(icon)).is_some();
        brought_back(windows_duplicate(icon), recorded)
    }

    /// The icons the Tray page lists: those on the bar, the hidden ones,
    /// Windows' own that are off, then those brought back that Windows shows
    /// none of now.
    pub(in crate::app::state) fn tray_lines(&self) -> Vec<TrayLine> {
        let arranged = self.tray_arranged();
        let icons = &self.tray.live.icons;
        let line = |index: &usize, on_bar: bool, off: bool| {
            let icon = &icons[*index];
            let windows = match (windows_duplicate(icon), off) {
                (_, true) => Some(WindowsTrayLine::Off),
                (true, false) => Some(WindowsTrayLine::BroughtBack),
                (false, false) => None,
            };
            TrayLine { id: cell_id(icon.key), name: icon_label(icon.key, &icon.tip, self.catalog()), on_bar, windows }
        };
        let mut lines: Vec<TrayLine> = arranged.bar.iter().map(|index| line(index, true, false)).collect();
        lines.extend(arranged.hidden.iter().map(|index| line(index, false, false)));
        lines.extend(arranged.off.iter().map(|index| line(index, false, true)));
        let live: Vec<LiveIconKey> = icons.iter().map(|icon| icon.key).collect();
        let records = self.settings.session.store().tray_icons();
        lines.extend(windows_absent_lines(records, &live, self.tray.role.holds()).into_iter().map(|(icon, on_bar)| TrayLine {
            id: cell_id(LiveIconKey::Guid(icon.guid())),
            name: self.catalog().text(windows_icon_name(icon)).to_owned(),
            on_bar,
            windows: Some(WindowsTrayLine::Absent { in_use_only: icon.shows_only_in_use() }),
        }));
        lines
    }

    /// Give the icon `id` back its default place: its record goes, as one
    /// step of the bar's history, and the chip says so with Undo.
    pub(in crate::app::state) fn tray_use_default(&mut self, id: u64) {
        let live = self.tray.live.icons.iter().find(|icon| cell_id(icon.key) == id).map(identity_of);
        let absent = || windows_icon_of(id).map(|icon| TrayIdentity { slot: TraySlot::Guid(icon.guid()), app: None });
        let Some(identity) = live.or_else(absent) else {
            return;
        };
        let store = self.settings.session.store();
        let operations = tray_default_operations(store, &identity);
        if operations.is_empty() {
            return;
        }
        // A second record for the icon, kept unused until now, takes over.
        let after = store.with_operations(&operations).ok();
        let lands = after.and_then(|(after, _)| tray_record_for(after.tray_icons(), &identity).and_then(|record| record.place));
        let line = Phrase::new(default_line(lands)).with("app", self.tray_icon_label(id));
        self.commit_hive_edit(STEP_TRAY_DEFAULT, &operations, line);
        self.refresh_tray();
    }
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::{brought_back, default_line, icon_label, windows_absent_lines, windows_icon_of};
    use crate::app::state::tray::cell_id;
    use crate::config::{TrayPlace, store_from_text};
    use crate::locale::Catalog;
    use crate::tray::{LiveIconKey, WindowsIcon};
    use crate::ui::copy::{ShownText, TRAY_MOVED_DEFAULT, TRAY_MOVED_TO_BAR, TRAY_MOVED_TO_HIDDEN};

    #[test]
    fn a_brought_back_icon_windows_shows_none_of_is_listed_only_while_hexway_holds_the_tray() {
        let store = store_from_text(
            "[tray_icon.v]\nguid = {7820AE73-23E3-4229-82C1-E41CB67D5B9C}\nplace = bar\n\n\
             [tray_icon.m]\nguid = {7820AE82-23E3-4229-82C1-E41CB67D5B9C}\nplace = hidden\n\n\
             [tray_icon.n]\nguid = {7820AE74-23E3-4229-82C1-E41CB67D5B9C}\nplace = bar\n",
        );
        let network_live = [LiveIconKey::Guid(WindowsIcon::Network.guid())];
        let absent = windows_absent_lines(store.tray_icons(), &network_live, true);
        assert_eq!(absent, [(WindowsIcon::Volume, true), (WindowsIcon::Microphone, false)], "live, or without a record: not absent");
        assert!(windows_absent_lines(store.tray_icons(), &network_live, false).is_empty(), "beside the Windows taskbar");
    }

    #[test]
    fn only_windows_own_duplicate_with_a_record_is_brought_back() {
        assert!(brought_back(true, true));
        assert!(!brought_back(true, false), "off by default");
        assert!(!brought_back(false, true), "an app's icon, or one whose owner did not read");
    }

    #[test]
    fn the_line_says_back_to_the_default_only_when_the_icon_really_goes_off() {
        assert_eq!(default_line(None), TRAY_MOVED_DEFAULT);
        assert_eq!(default_line(Some(TrayPlace::Bar)), TRAY_MOVED_TO_BAR, "a second record takes over");
        assert_eq!(default_line(Some(TrayPlace::Hidden)), TRAY_MOVED_TO_HIDDEN);
    }

    #[test]
    fn windows_own_icons_go_by_their_fixed_names_and_every_other_by_its_tooltip() {
        let catalog = Catalog::english();
        let tip = [ShownText::clean("Speakers: 52%"), ShownText::clean("Headset")];
        assert_eq!(icon_label(LiveIconKey::Guid(WindowsIcon::Volume.guid()), &tip, catalog), "Volume (Windows)");
        let microphone = [ShownText::clean("Chat is using your microphone")];
        assert_eq!(icon_label(LiveIconKey::Guid(WindowsIcon::Microphone.guid()), &microphone, catalog), "Microphone in use (Windows)");
        let chat = [ShownText::clean("Chat - 3 unread")];
        assert_eq!(icon_label(LiveIconKey::Window { owner: 0x100, uid: 1 }, &chat, catalog), "Chat - 3 unread");
        assert_eq!(icon_label(LiveIconKey::Guid(0x1234), &chat, catalog), "Chat - 3 unread", "an app's own GUID");
    }

    #[test]
    fn an_absent_windows_icon_is_found_by_the_id_it_would_have() {
        for icon in WindowsIcon::ALL {
            assert_eq!(windows_icon_of(cell_id(LiveIconKey::Guid(icon.guid()))), Some(icon));
        }
        assert_eq!(windows_icon_of(cell_id(LiveIconKey::Window { owner: 1, uid: 1 })), None);
    }
}
