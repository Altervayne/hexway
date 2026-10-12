//! The quick settings panel's input: the wheel over the volume row hands on
//! notches, never a level, so a thirty-notch spin is held by the ear guard;
//! Page Up moves a slider 10; and a session or an output that takes no level
//! is asked for none, by the keys or the wheel.

// -- Crate Imports --
use super::{QuickSettingsPanel, Target};
use crate::config::BarStyle;
use crate::locale::Catalog;
use crate::render::LogicalPoint;
use crate::ui::copy::ShownText;
use crate::ui::status::panel_input::{PanelAction, PanelKey, PanelPointer};
use crate::ui::status::status_view::{MixerFeed, MixerLine, QuickSettingsFeed, VolumeShown};

fn panel(settable: bool, session_settable: bool) -> QuickSettingsPanel {
    let line = MixerLine {
        key: 7,
        name: ShownText::clean("Player"),
        icon: None,
        system: false,
        level: 50,
        muted: false,
        ended: false,
        settable: session_settable,
    };
    let feed = QuickSettingsFeed {
        volume: VolumeShown::Level { level: 40, muted: false },
        settable,
        mixer: MixerFeed::Open(vec![line]),
        ..QuickSettingsFeed::default()
    };
    QuickSettingsPanel::new(feed, Catalog::english(), BarStyle::Premium)
}

/// The middle of the volume row, in the panel window's DIPs.
fn over_volume(panel: &QuickSettingsPanel) -> LogicalPoint {
    let inside = panel.frame().panel_rect(panel.size_inside());
    let row = panel.geometry().volume;
    LogicalPoint {
        x: inside.left + (row.left + row.right) / 2.0,
        y: inside.top + (row.top + row.bottom) / 2.0,
    }
}

#[test]
fn a_thirty_notch_wheel_over_the_volume_asks_notches_never_a_level() {
    let mut panel = panel(true, true);
    let position = over_volume(&panel);
    let outcome = panel.on_pointer(PanelPointer::Wheel { position, delta: 30 * 120 });
    assert_eq!(outcome.action, Some(PanelAction::VolumeNotches(30)));
    let half = panel.on_pointer(PanelPointer::Wheel { position, delta: 60 });
    assert_eq!(half.action, None, "half a notch waits for the rest");
    let rest = panel.on_pointer(PanelPointer::Wheel { position, delta: -180 });
    assert_eq!(rest.action, Some(PanelAction::VolumeNotches(-1)));
}

#[test]
fn page_up_moves_a_slider_ten() {
    let mut panel = panel(true, true);
    panel.focus = Target::Volume;
    assert_eq!(panel.on_key(PanelKey::PageUp).action, Some(PanelAction::SetVolume(50)));
    assert_eq!(panel.on_key(PanelKey::Right).action, Some(PanelAction::SetVolume(42)));
    panel.focus = Target::SessionVolume(7);
    assert_eq!(panel.on_key(PanelKey::PageDown).action, Some(PanelAction::SetSessionVolume { key: 7, level: 40 }));
}

#[test]
fn a_session_or_an_output_that_takes_no_level_is_asked_none() {
    let mut refused = panel(true, false);
    refused.focus = Target::SessionVolume(7);
    assert_eq!(refused.on_key(PanelKey::PageUp).action, None);
    assert!(!refused.targets().contains(&Target::SessionVolume(7)), "Tab never lands on it");
    let mut fixed = panel(false, true);
    fixed.focus = Target::Volume;
    assert_eq!(fixed.on_key(PanelKey::PageUp).action, None);
    assert_eq!(fixed.on_key(PanelKey::End).action, None);
    let position = over_volume(&fixed);
    assert_eq!(fixed.on_pointer(PanelPointer::Wheel { position, delta: 120 }).action, None);
}
