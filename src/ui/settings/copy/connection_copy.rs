//! The words of the Quick settings page's other rows: which icons the status
//! cluster shows, naming the network, the guard on Bluetooth off, and the
//! personality (the mark showing status, calm on energy saver, the startup
//! reveal); and the steps each change makes.

// -- Crate Imports --
use super::row_copy::{RowCopy, copy};
use crate::locale::TextKey;

const GROUP_ICONS: TextKey = TextKey::new("settings.group.status_icons");
const GROUP_RADIOS: TextKey = TextKey::new("settings.group.radios");
const GROUP_PERSONALITY: TextKey = TextKey::new("settings.group.personality");

pub const ICON_NETWORK: RowCopy = copy(
    GROUP_ICONS,
    TextKey::new("settings.row.icon_network.label"),
    TextKey::new("settings.row.icon_network.help"),
    TextKey::new("settings.row.icon_network.keywords"),
)
.with_step(TextKey::new("settings.row.icon_network.step"));
pub const ICON_VOLUME: RowCopy = copy(
    GROUP_ICONS,
    TextKey::new("settings.row.icon_volume.label"),
    TextKey::new("settings.row.icon_volume.help"),
    TextKey::new("settings.row.icon_volume.keywords"),
)
.with_step(TextKey::new("settings.row.icon_volume.step"));
pub const ICON_BATTERY: RowCopy = copy(
    GROUP_ICONS,
    TextKey::new("settings.row.icon_battery.label"),
    TextKey::new("settings.row.icon_battery.help"),
    TextKey::new("settings.row.icon_battery.keywords"),
)
.with_step(TextKey::new("settings.row.icon_battery.step"));
pub const NETWORK_NAME: RowCopy = copy(
    GROUP_RADIOS,
    TextKey::new("settings.row.network_name.label"),
    TextKey::new("settings.row.network_name.help"),
    TextKey::new("settings.row.network_name.keywords"),
)
.with_step(TextKey::new("settings.row.network_name.step"));
pub const BLUETOOTH_GUARD: RowCopy = copy(
    GROUP_RADIOS,
    TextKey::new("settings.row.bluetooth_guard.label"),
    TextKey::new("settings.row.bluetooth_guard.help"),
    TextKey::new("settings.row.bluetooth_guard.keywords"),
)
.with_step(TextKey::new("settings.row.bluetooth_guard.step"))
.with_detail(&super::sheet_copy::BLUETOOTH_SHEET);
pub const LIVING_MARK: RowCopy = copy(
    GROUP_PERSONALITY,
    TextKey::new("settings.row.living_mark.label"),
    TextKey::new("settings.row.living_mark.help"),
    TextKey::new("settings.row.living_mark.keywords"),
)
.with_step(TextKey::new("settings.row.living_mark.step"));
pub const CALM_ON_SAVER: RowCopy = copy(
    GROUP_PERSONALITY,
    TextKey::new("settings.row.calm_on_saver.label"),
    TextKey::new("settings.row.calm_on_saver.help"),
    TextKey::new("settings.row.calm_on_saver.keywords"),
)
.with_step(TextKey::new("settings.row.calm_on_saver.step"));
pub const STARTUP_REVEAL: RowCopy = copy(
    GROUP_PERSONALITY,
    TextKey::new("settings.row.startup_reveal.label"),
    TextKey::new("settings.row.startup_reveal.help"),
    TextKey::new("settings.row.startup_reveal.keywords"),
)
.with_step(TextKey::new("settings.row.startup_reveal.step"));
