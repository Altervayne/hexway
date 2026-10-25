//! The Tray page's lines under a click: each button does what it says on
//! its line, an off line's two moves, a brought-back line's move and its
//! default, an absent line's default alone, an app's line its one move, and
//! an action a line does not offer does nothing.

use super::{TrayLine, WindowsTrayLine};
use crate::config::BarStyle;
use crate::locale::Catalog;
use crate::ui::settings::SettingsView;
use crate::ui::settings::outcome::SettingsAction;
use crate::ui::settings::rows::RowId;
use crate::ui::settings::target::Target;
use crate::ui::settings::test_model::model;

/// A view whose Tray page lists an off icon (1), a brought-back one on the
/// bar (2), an absent one (3), and an app's icon among the hidden ones (4).
fn view() -> SettingsView {
    let line = |id: u64, on_bar: bool, windows: Option<WindowsTrayLine>| TrayLine { id, name: String::new(), on_bar, windows };
    let mut model = model();
    model.calendar.tray = vec![
        line(1, false, Some(WindowsTrayLine::Off)),
        line(2, true, Some(WindowsTrayLine::BroughtBack)),
        line(3, false, Some(WindowsTrayLine::Absent { in_use_only: true })),
        line(4, false, None),
    ];
    SettingsView::new(model, BarStyle::Premium, Catalog::english())
}

/// What the button `action` on line `line` asks for.
fn clicked(line: usize, action: usize) -> SettingsAction {
    view().status_activate(Target::Line(RowId::TrayIcons, line * 4 + action)).expect("a status row").action
}

#[test]
fn each_line_s_buttons_do_what_they_say() {
    assert_eq!(clicked(0, 0), SettingsAction::MoveTrayIcon { id: 1, to_bar: true }, "off: on the bar");
    assert_eq!(clicked(0, 1), SettingsAction::MoveTrayIcon { id: 1, to_bar: false }, "off: among the hidden icons");
    assert_eq!(clicked(1, 1), SettingsAction::MoveTrayIcon { id: 2, to_bar: false }, "brought back: the other place");
    assert_eq!(clicked(1, 2), SettingsAction::TrayUseDefault(2), "brought back: its default");
    assert_eq!(clicked(2, 2), SettingsAction::TrayUseDefault(3), "absent: its default");
    assert_eq!(clicked(3, 0), SettingsAction::MoveTrayIcon { id: 4, to_bar: true }, "an app's icon: its one move");
}

#[test]
fn an_action_a_line_does_not_offer_does_nothing() {
    assert_eq!(clicked(0, 2), SettingsAction::None, "an off icon has no record to remove");
    assert_eq!(clicked(1, 0), SettingsAction::None, "already on the bar");
    assert_eq!(clicked(2, 0), SettingsAction::None, "no move while Windows shows none");
    assert_eq!(clicked(3, 2), SettingsAction::None, "an app's icon has no default to go back to");
    assert_eq!(clicked(9, 0), SettingsAction::None, "no such line");
}
