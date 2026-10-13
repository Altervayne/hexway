//! The quick settings panel's radios and rows to Windows' pages, by the
//! pointer and the keys: a click on a tile asks for its radio's other state,
//! a tile that waits for Windows or is unavailable takes no click, a radio
//! Windows does not let Hexway set opens its own page, Wi-Fi's split opens
//! Windows' list, the strip's button keeps Bluetooth off, each row opens its
//! page, energy saver has a row only with a battery, the focus starts on the
//! first tile, and on a short screen the wheel and the keys scroll the rows
//! above the footer.

// -- Crate Imports --
use super::{QuickSettingsPanel, Target};
use super::geometry::Geometry;
use crate::config::BarStyle;
use crate::locale::Catalog;
use crate::render::{LogicalPoint, LogicalRect};
use crate::ui::status::connection_view::{
    BatteryShown, PowerShown, RadioName, RadioShown, RadioStateShown, RadioStrip,
};
use crate::ui::status::panel_input::{PanelAction, PanelKey, PanelPointer, WindowsPage};
use super::geometry::ROW;
use crate::ui::status::status_view::{QuickSettingsFeed, VolumeShown};

fn tile(name: RadioName, state: RadioStateShown, pending: Option<bool>, settable: bool) -> RadioShown {
    RadioShown { name, state, pending, settable }
}

fn panel_with(radios: Vec<RadioShown>, strip: RadioStrip, battery: bool) -> QuickSettingsPanel {
    let battery = battery.then_some(BatteryShown { percent: Some(80), charging: false, full: false, minutes_left: None });
    let feed = QuickSettingsFeed {
        volume: VolumeShown::Level { level: 40, muted: false },
        settable: true,
        radios,
        strip,
        power: PowerShown { battery, energy_saver: false, mode: None },
        ..QuickSettingsFeed::default()
    };
    QuickSettingsPanel::new(feed, Catalog::english(), BarStyle::Premium)
}

fn both() -> Vec<RadioShown> {
    vec![
        tile(RadioName::WiFi, RadioStateShown::On, None, true),
        tile(RadioName::Bluetooth, RadioStateShown::Off, None, true),
    ]
}

/// A click in the middle of `rect`, in the panel's own DIPs.
fn click(panel: &mut QuickSettingsPanel, rect: LogicalRect) -> Option<(PanelAction, bool)> {
    let inside = panel.frame().panel_rect(panel.size_inside());
    let point = LogicalPoint {
        x: inside.left + (rect.left + rect.right) / 2.0,
        y: inside.top + (rect.top + rect.bottom) / 2.0,
    };
    panel.on_pointer(PanelPointer::Pressed(point));
    let outcome = panel.on_pointer(PanelPointer::Released(point));
    outcome.action.map(|action| (action, outcome.dismiss))
}

/// A tile's body, clear of its split.
fn body(rect: LogicalRect) -> LogicalRect {
    LogicalRect {
        right: Geometry::tile_split(rect).left - 1.0,
        ..rect
    }
}

#[test]
fn a_tile_asks_for_its_radio_and_wifis_split_opens_windows_list() {
    let mut panel = panel_with(both(), RadioStrip::None, false);
    let [Some(wifi), Some(bluetooth)] = panel.geometry().tiles else {
        panic!("two tiles");
    };
    assert_eq!(click(&mut panel, body(wifi)), Some((PanelAction::ToggleRadio(RadioName::WiFi), false)));
    assert_eq!(click(&mut panel, bluetooth), Some((PanelAction::ToggleRadio(RadioName::Bluetooth), false)));
    let split = Geometry::tile_split(wifi);
    assert_eq!(click(&mut panel, split), Some((PanelAction::OpenWindowsPage(WindowsPage::WifiList), true)), "it closes first");
}

#[test]
fn a_waiting_or_unavailable_tile_takes_no_click_and_one_windows_keeps_opens_its_page() {
    let waiting = vec![
        tile(RadioName::WiFi, RadioStateShown::On, Some(false), true),
        tile(RadioName::Bluetooth, RadioStateShown::Unavailable, None, true),
    ];
    let mut panel = panel_with(waiting, RadioStrip::None, false);
    let [Some(wifi), Some(bluetooth)] = panel.geometry().tiles else {
        panic!("two tiles");
    };
    assert_eq!(click(&mut panel, body(wifi)), None, "a double click toggles once");
    assert_eq!(click(&mut panel, bluetooth), None, "unavailable does nothing");
    let refused = vec![tile(RadioName::Bluetooth, RadioStateShown::On, None, false)];
    let mut read_only = panel_with(refused, RadioStrip::None, false);
    let [Some(only), None] = read_only.geometry().tiles else {
        panic!("one tile");
    };
    let page = PanelAction::OpenWindowsPage(WindowsPage::RadioSettings(RadioName::Bluetooth));
    assert_eq!(click(&mut read_only, only), Some((page, true)));
    assert_eq!(only.left, 16.0, "one tile keeps the left");
}

#[test]
fn the_strip_keeps_bluetooth_off_and_each_row_opens_its_page() {
    let mut panel = panel_with(both(), RadioStrip::KeepOff, true);
    let geometry = panel.geometry();
    let strip = geometry.strip.expect("the strip shows");
    let button = Geometry::strip_button(strip, panel.keep_off_width);
    assert_eq!(click(&mut panel, button), Some((PanelAction::KeepBluetoothOff, false)));
    let saver = geometry.energy_saver.expect("a battery gives energy saver a row");
    assert_eq!(click(&mut panel, saver), Some((PanelAction::OpenWindowsPage(WindowsPage::EnergySaver), true)));
    assert_eq!(click(&mut panel, geometry.power_mode), Some((PanelAction::OpenWindowsPage(WindowsPage::PowerMode), true)));
    let pages = [WindowsPage::Airplane, WindowsPage::DoNotDisturb, WindowsPage::NightLight];
    for (row, page) in geometry.links.into_iter().zip(pages) {
        assert_eq!(click(&mut panel, row), Some((PanelAction::OpenWindowsPage(page), true)));
    }
    let refused = panel_with(both(), RadioStrip::Refused, false);
    assert!(!refused.targets().contains(&Target::KeepOff), "a refusal has no button");
    assert!(refused.geometry().energy_saver.is_none(), "no battery, no energy saver row");
    assert!(!refused.targets().contains(&Target::EnergySaver));
}

#[test]
fn the_focus_starts_on_the_first_tile_and_the_keys_press_it() {
    let mut panel = panel_with(both(), RadioStrip::None, false);
    assert_eq!(panel.focus, Target::Tile(RadioName::WiFi));
    assert_eq!(panel.on_key(PanelKey::Enter).action, Some(PanelAction::ToggleRadio(RadioName::WiFi)));
    panel.on_key(PanelKey::Tab { back: false });
    assert_eq!(panel.focus, Target::WifiList, "Wi-Fi's split is its own stop");
    panel.on_key(PanelKey::Tab { back: false });
    assert_eq!(panel.on_key(PanelKey::Space).action, Some(PanelAction::ToggleRadio(RadioName::Bluetooth)));
    let without = panel_with(Vec::new(), RadioStrip::None, false);
    assert_eq!(without.focus, Target::Quiet, "no radio: the first target, Quiet mode's tile");
    let order = panel_with(both(), RadioStrip::KeepOff, true).targets();
    let at = |target| order.iter().position(|found| *found == target).expect("listed");
    assert!(at(Target::Tile(RadioName::Bluetooth)) < at(Target::KeepOff) && at(Target::KeepOff) < at(Target::Quiet));
    assert!(at(Target::Quiet) < at(Target::Focus) && at(Target::Focus) < at(Target::Mute));
    assert!(at(Target::Output) < at(Target::EnergySaver) && at(Target::PowerMode) < at(Target::Link(0)));
    assert_eq!(order.last(), Some(&Target::Gear));
}

#[test]
fn on_a_short_screen_the_wheel_and_the_keys_scroll_the_rows_above_the_footer() {
    let mut panel = panel_with(both(), RadioStrip::None, true);
    let full = panel.geometry();
    let short = full.height - 3.0 * ROW + panel.frame().margins_across();
    panel.fit_height(short);
    let overflow = panel.geometry().overflow;
    assert_eq!(overflow, 3.0 * ROW);
    let geometry = panel.geometry();
    let gear = geometry.gear();
    assert!(geometry.links.iter().any(|row| row.bottom > geometry.footer.top), "rows run under the footer");
    let centre = LogicalPoint { x: (gear.left + gear.right) / 2.0, y: (gear.top + gear.bottom) / 2.0 };
    assert_eq!(panel.target_at(centre), Some(Target::Gear), "the gear wins over a row scrolled under it");
    let under = LogicalPoint { x: 40.0, y: geometry.footer.top + 4.0 };
    assert_eq!(panel.target_at(under), None, "a row under the footer takes no click");
    let inside = panel.frame().panel_rect(panel.size_inside());
    let over_links = LogicalPoint { x: inside.left + 100.0, y: inside.top + panel.geometry().links[0].top + 4.0 };
    let outcome = panel.on_pointer(PanelPointer::Wheel { position: over_links, delta: -120 });
    assert!(outcome.redraw);
    assert_eq!(panel.body_scroll, ROW, "one notch, one row");
    panel.on_pointer(PanelPointer::Wheel { position: over_links, delta: -1200 });
    assert_eq!(panel.body_scroll, overflow, "never past the last row");
    panel.on_pointer(PanelPointer::Wheel { position: over_links, delta: 1200 });
    assert_eq!(panel.body_scroll, 0.0);
    panel.focus = Target::PowerMode;
    panel.on_key(PanelKey::Tab { back: false });
    let geometry = panel.geometry();
    assert_eq!(panel.focus, Target::Link(0));
    assert!(geometry.links[0].bottom <= geometry.footer.top, "the focused row scrolls into view");
    panel.focus = Target::Tile(RadioName::Bluetooth);
    panel.on_key(PanelKey::Tab { back: true });
    assert_eq!(panel.focus, Target::WifiList);
    assert!(panel.geometry().tiles[0].is_some_and(|tile| tile.top >= 0.0), "and back up past the top");
}
