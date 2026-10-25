//! The tray as the bar shows it, from the newest hand-over: each live icon
//! matched to the person's record and to Windows' own choice, arranged into
//! the icons on the bar, the hidden ones and the ones off, and given to the
//! main bar; every other bar shows none. After each frame the main bar
//! draws, the tray thread learns where the icons now are, in screen pixels,
//! for the apps that ask.

// -- Crate Imports --
use super::super::AppState;
use super::tray_windows_icons::icon_label;
use crate::config::{AppIconTarget, TrayIdentity, TraySlot, tray_record_for};
use crate::platform::{ScreenRectangle, TrayIconCopy, resolved_program};
use crate::render::{DpiScale, LogicalRect};
use crate::tray::{
    LiveIcon, LiveIconKey, PlaceFacts, RectBook, TrayArrangement, TrayPicture, arrange, balloon_unread, duplicates_hexway,
    windows_promotes,
};
use crate::ui::{TrayCellShown, TrayShown};

/// A live icon's id while it lives: FNV-1a over its key, the same for the
/// same icon in every hand-over.
pub(in crate::app::state) fn cell_id(key: LiveIconKey) -> u64 {
    let mut hash: u64 = 0xcbf2_9ce4_8422_2325;
    let mut mix = |bytes: &[u8]| {
        for byte in bytes {
            hash ^= u64::from(*byte);
            hash = hash.wrapping_mul(0x0000_0100_0000_01b3);
        }
    };
    match key {
        LiveIconKey::Guid(guid) => {
            mix(b"guid");
            mix(&guid.to_le_bytes());
        }
        LiveIconKey::Window { owner, uid } => {
            mix(b"window");
            mix(&owner.to_le_bytes());
            mix(&uid.to_le_bytes());
        }
    }
    hash
}

/// The program an icon's app runs, as a record names it.
pub(super) fn program_of(icon: &LiveIcon<std::sync::Arc<TrayIconCopy>>) -> Option<String> {
    icon.program.as_ref().map(|program| resolved_program(program.as_str()))
}

/// What a live icon is, for its record.
pub(super) fn identity_of(icon: &LiveIcon<std::sync::Arc<TrayIconCopy>>) -> TrayIdentity {
    let slot = match icon.key {
        LiveIconKey::Guid(guid) => TraySlot::Guid(guid),
        LiveIconKey::Window { uid, .. } => TraySlot::Uid(uid),
    };
    TrayIdentity { slot, app: program_of(icon).map(AppIconTarget::Path) }
}

/// Whether a live icon is one of Windows' own Hexway shows its own of:
/// Explorer added it.
pub(super) fn windows_duplicate(icon: &LiveIcon<std::sync::Arc<TrayIconCopy>>) -> bool {
    matches!(icon.key, LiveIconKey::Guid(guid) if duplicates_hexway(guid, program_of(icon).as_deref()))
}

impl AppState {
    /// Where each live icon shows: on the bar, hidden or off, each a live
    /// index, in order.
    pub(super) fn tray_arranged(&self) -> TrayArrangement {
        let records = self.settings.session.store().tray_icons();
        let live = &self.tray.live;
        let facts: Vec<PlaceFacts> = live
            .icons
            .iter()
            .map(|icon| {
                let program = program_of(icon);
                let guid = match icon.key {
                    LiveIconKey::Guid(guid) => Some(guid),
                    LiveIconKey::Window { .. } => None,
                };
                let blinking = self.tray.blinking.iter().any(|(id, _)| *id == cell_id(icon.key));
                PlaceFacts {
                    record: tray_record_for(records, &identity_of(icon)).map(|record| (record.place, record.order)),
                    windows_duplicate: windows_duplicate(icon),
                    promoted: windows_promotes(&live.promoted, program.as_deref(), icon.uid, guid),
                    arrival: icon.arrival,
                    hidden_by_app: icon.hidden && !blinking,
                }
            })
            .collect();
        arrange(&facts)
    }

    /// The tray as the main bar shows it, with every icon's live index in
    /// the same order: the bar's, then the hidden ones'. An icon off shows
    /// nowhere.
    pub(super) fn tray_shown(&self) -> (TrayShown, Vec<usize>, Vec<usize>) {
        let live = &self.tray.live;
        let arranged = self.tray_arranged();
        let cell = |index: &usize| self.tray_cell(&live.icons[*index]);
        let ink = self.settings.palette.text_primary;
        let packed = |channel: f32| u32::from((channel * 255.0).round().clamp(0.0, 255.0) as u8);
        let mut shown = TrayShown {
            on_bar: arranged.bar.iter().map(cell).collect(),
            hidden: arranged.hidden.iter().map(cell).collect(),
            ink: (packed(ink.red) << 16) | (packed(ink.green) << 8) | packed(ink.blue),
            drop_at: None,
        };
        shown.drop_at = self.drop_markers(&shown).0;
        (shown, arranged.bar, arranged.hidden)
    }

    fn tray_cell(&self, icon: &LiveIcon<std::sync::Arc<TrayIconCopy>>) -> TrayCellShown {
        let id = cell_id(icon.key);
        let readable = matches!(icon.picture, TrayPicture::Copied(_)) && !self.tray.unreadable.contains(&icon.picture_serial);
        TrayCellShown {
            id,
            name: icon_label(icon.key, &icon.tip, self.catalog()),
            picture: readable.then_some(icon.picture_serial),
            previous: self.tray.landed.iter().find(|(landed, _)| *landed == id).map(|(_, serial)| *serial),
            tip: icon.tip.clone(),
            unread: icon.balloon.as_ref().is_some_and(|balloon| {
                balloon_unread(balloon.serial, self.tray.seen_balloon, self.tray.balloons.answered())
            }),
            refused: self.tray.refused.contains(&id),
            blank: icon.hidden,
        }
    }

    /// The bar that shows the tray: the main bar, when it shows the module.
    pub(super) fn tray_bar(&self) -> Option<usize> {
        self.bars.iter().position(|bar| bar.spec.is_main && bar.spec.lineup.contains(crate::config::BarModule::Tray))
    }

    /// Give the main bar the tray as it now is, and every other bar none.
    pub(in crate::app::state) fn refresh_tray(&mut self) {
        let tray_bar = self.tray_bar();
        let (shown, _, _) = self.tray_shown();
        for (index, bar) in self.bars.iter_mut().enumerate() {
            let mine = if Some(index) == tray_bar { shown.clone() } else { TrayShown::default() };
            if bar.bar.set_tray(mine) {
                bar.handle.invalidate_all();
            }
        }
        if let Some(index) = tray_bar {
            self.request_tray_pictures(index);
        }
        self.refresh_tray_panel();
        self.drop_undrawn_tray_pictures();
        let lines = self.tray_lines();
        if lines != self.tray.listed {
            self.tray.listed = lines;
            if self.settings_app.instance.is_some() {
                self.refresh_settings_window();
            }
        }
    }

    /// The bar at `index` drew a frame: when it shows the tray, the tray
    /// thread learns where its icons are, and the pictures it wants are asked
    /// for.
    pub(in crate::app::state) fn follow_tray_drawn(&mut self, index: usize) {
        if self.tray_bar() != Some(index) || !self.tray.role.holds() {
            return;
        }
        let Some(bar) = self.bars.get(index) else {
            return;
        };
        let rects = bar.bar.tray_rects();
        let scale = DpiScale::from_dots_per_inch(bar.dpi);
        let origin = bar.handle.screen_bounds();
        let to_screen = |rect: LogicalRect| {
            let screen = ScreenRectangle {
                left: origin.left + scale.logical_to_physical(rect.left),
                top: origin.top + scale.logical_to_physical(rect.top),
                right: origin.left + scale.logical_to_physical(rect.right),
                bottom: origin.top + scale.logical_to_physical(rect.bottom),
            };
            (screen.left, screen.top, screen.right, screen.bottom)
        };
        let keys: Vec<(u64, LiveIconKey)> = self.tray.live.icons.iter().map(|icon| (cell_id(icon.key), icon.key)).collect();
        let book = RectBook {
            cells: rects
                .cells
                .iter()
                .filter_map(|(id, rect)| keys.iter().find(|(known, _)| known == id).map(|(_, key)| (*key, to_screen(*rect))))
                .collect(),
            chevron: rects.chevron.map(to_screen),
            anchor: rects.first.map(to_screen),
        };
        if let Some(host) = self.tray.role.host() {
            host.set_rect_book(book);
        }
        self.request_tray_pictures(index);
    }
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::cell_id;
    use crate::tray::LiveIconKey;

    #[test]
    fn an_icon_keeps_its_id_and_two_icons_never_share_one() {
        let window = LiveIconKey::Window { owner: 0x100, uid: 1 };
        assert_eq!(cell_id(window), cell_id(LiveIconKey::Window { owner: 0x100, uid: 1 }));
        assert_ne!(cell_id(window), cell_id(LiveIconKey::Window { owner: 0x100, uid: 2 }));
        assert_ne!(cell_id(window), cell_id(LiveIconKey::Window { owner: 0x101, uid: 1 }));
        assert_ne!(cell_id(LiveIconKey::Guid(0x100)), cell_id(LiveIconKey::Guid(0x101)));
        assert_ne!(cell_id(LiveIconKey::Guid(1)), cell_id(LiveIconKey::Window { owner: 0, uid: 1 }));
    }
}
