//! The Quick Link menu on Hexway's Start, Windows' own Win+X menu copied:
//! a right-click on the Start button, or Win+X while Hexway takes the
//! shortcuts, opens it standing off Start, taking the keyboard with no row
//! marked; a second right-click or Win+X closes it. Each item
//! hides the menu, then runs: Windows' tools and settings pages through the
//! launcher, Terminal as Terminal's automatic choice opens it (Windows
//! Terminal, else Windows PowerShell), as administrator for its second row,
//! Search as Start, Desktop as Show desktop. "Shut down or sign out" opens
//! its own list as a submenu beside the menu; its rows run the session
//! actions, Shut down and Restart Windows' other way when Shift named it.
//! Access keys are underlined as Windows' "Underline access keys" says, read
//! with the menu delay as the menu opens.

// -- Crate Imports --
use super::super::AppState;
use super::super::start_close::StartClose;
use super::super::start_lifecycle::StartSource;
use crate::app::power_command::start_power;
use crate::app::windows::menu_capture::MenuCapture;
use crate::config::TerminalChoice;
use crate::platform::{Foreground, LaunchRequest, WindowHandle, foreground, keyboard_cues, menu_show_delay};
use crate::ui::{
    FlyoutKind, MenuAction, QuickAction, QuickLinkFacts, QuickLinkItem, QuickLinkScope, StartRun, WidgetAction,
    WindowButtonHit, WindowFlyout, quick_link_rows,
};

/// What the menu opens for: no button, so every window button still answers
/// as itself while it is open.
const QUICK_LINK_KEY: u64 = 0x5155_4943_4B4C_4E4B;
const QUICK_LINK_HIT: WindowButtonHit = WindowButtonHit::Slot(QUICK_LINK_KEY);

/// The settings page, program or tool an item opens, by its full path where
/// it is a file, so no folder before Windows' own is searched.
fn item_target(item: QuickLinkItem) -> Option<&'static str> {
    Some(match item {
        QuickLinkItem::InstalledApps => "ms-settings:appsfeatures",
        QuickLinkItem::MobilityCenter => "%SystemRoot%\\System32\\mblctr.exe",
        QuickLinkItem::PowerOptions => "ms-settings:powersleep",
        QuickLinkItem::EventViewer => "%SystemRoot%\\System32\\eventvwr.msc",
        QuickLinkItem::System => "ms-settings:about",
        QuickLinkItem::DeviceManager => "%SystemRoot%\\System32\\devmgmt.msc",
        QuickLinkItem::NetworkConnections => "ms-settings:network-advancedsettings",
        QuickLinkItem::DiskManagement => "%SystemRoot%\\System32\\diskmgmt.msc",
        QuickLinkItem::ComputerManagement => "%SystemRoot%\\System32\\compmgmt.msc",
        _ => return None,
    })
}

/// The action an item is, where Hexway already has it.
fn item_action(item: QuickLinkItem) -> Option<QuickAction> {
    Some(match item {
        QuickLinkItem::TaskManager => QuickAction::TaskManager,
        QuickLinkItem::Settings => QuickAction::OpenSettings,
        QuickLinkItem::FileExplorer => QuickAction::FileExplorer,
        QuickLinkItem::Run => QuickAction::RunDialog,
        QuickLinkItem::Desktop => QuickAction::ShowDesktop,
        QuickLinkItem::SignOut => QuickAction::SignOut,
        QuickLinkItem::Sleep => QuickAction::Sleep,
        QuickLinkItem::Hibernate => QuickAction::Hibernate,
        QuickLinkItem::ShutDown => QuickAction::ShutDown,
        QuickLinkItem::Restart => QuickAction::Restart,
        _ => return None,
    })
}

/// Whether an item opens a shell, as administrator or not: Terminal's two
/// rows, whichever shell they name.
fn shell_elevated(item: QuickLinkItem) -> Option<bool> {
    match item {
        QuickLinkItem::Terminal => Some(false),
        QuickLinkItem::TerminalAdmin => Some(true),
        _ => None,
    }
}

/// What Start runs for a power item chosen with Shift (`shifted`) or not:
/// Windows' other way for Shut down and Restart only.
fn power_run(action: QuickAction, shifted: bool) -> StartRun {
    match shifted {
        true => StartRun::ShiftedPower(action),
        false => StartRun::Quick(action),
    }
}

impl AppState {
    /// Whether the Quick Link menu is open.
    pub(in crate::app::state) fn quick_link_open(&self) -> bool {
        self.flyout.visible && self.flyout.flyout.as_ref().is_some_and(|flyout| flyout.kind() == FlyoutKind::QuickLink)
    }

    /// Open the Quick Link menu from the Start button of `bar`, Start leaving
    /// first when it is open.
    pub(in crate::app::state) fn open_quick_link(&mut self, bar: WindowHandle) {
        let Some(anchor) = self.bars.iter().find(|instance| instance.handle == bar).and_then(|instance| instance.bar.start_menu_anchor()) else {
            return;
        };
        self.close_start(StartClose::HandOver);
        let rows = quick_link_rows(QuickLinkScope::Top, &self.quick_link_facts(), self.catalog());
        let style = self.settings.effective.look.start_style;
        let flyout = WindowFlyout::new(FlyoutKind::QuickLink, rows, style, None, self.catalog())
            .without_mark()
            .with_access_cues(keyboard_cues());
        // Nothing of an earlier submenu's pointer rest carries over.
        self.hide_submenu();
        self.flyout.submenu.delay = menu_show_delay();
        let front = match foreground() {
            Foreground::Window(bits) => Some(bits),
            Foreground::Hexway | Foreground::Nothing => None,
        };
        let return_to = self.return_window(front);
        self.flyout.captured = MenuCapture::default();
        self.flyout.anchor = Some(anchor);
        self.open_flyout(bar, QUICK_LINK_HIT, flyout, return_to);
    }

    /// Win+X: the menu opens on Start of the bar on the screen Start's
    /// hotkey opens on (else the first bar with a Start button), or closes
    /// when it is open.
    pub(in crate::app::state) fn toggle_quick_link_by_keyboard(&mut self) {
        if self.quick_link_open() {
            self.close_flyout(true);
            return;
        }
        let picked = match self.hotkey_source() {
            Some(StartSource::Bar { window, .. }) => Some(window),
            _ => None,
        };
        let first = || self.bars.iter().find(|bar| bar.bar.start_menu_anchor().is_some()).map(|bar| bar.handle);
        if let Some(bar) = picked.or_else(first) {
            self.open_quick_link(bar);
        }
    }

    /// Open "Shut down or sign out"'s list beside the menu, unless it is
    /// open; opened by the keyboard, its first row is marked.
    pub(in crate::app::state) fn open_power_submenu(&mut self, by_keyboard: bool) {
        let rows = quick_link_rows(QuickLinkScope::Power, &self.quick_link_facts(), self.catalog());
        let Some(flyout) = self.flyout.flyout.as_mut().filter(|flyout| flyout.child().is_none()) else {
            return;
        };
        let Some(opener) = flyout.row_of(MenuAction::QuickLink(QuickLinkItem::ShutDownOrSignOut)) else {
            return;
        };
        flyout.open_child(rows, opener, by_keyboard);
        self.place_and_draw_flyout();
    }

    /// What the menu knows of this PC as it opens.
    fn quick_link_facts(&self) -> QuickLinkFacts {
        let account = self.account_view();
        QuickLinkFacts {
            battery: self.status.power.battery_present(),
            windows_terminal: self.windows_terminal_installed(),
            power: account.power,
            sign_out: account.sessions.sign_out,
        }
    }

    /// Run `action` chosen in the Quick Link menu, `shifted` when Shift went
    /// with it. Returns whether it was the menu's.
    pub(in crate::app::state) fn run_quick_link_choice(&mut self, action: MenuAction, shifted: bool) -> bool {
        if !self.quick_link_open() {
            return false;
        }
        let MenuAction::QuickLink(item) = action else {
            return false;
        };
        let opened_on = self.flyout.opened_for.map(|(bar, _)| bar);
        if item == QuickLinkItem::ShutDownOrSignOut {
            self.open_power_submenu(self.flyout.submenu.by_keyboard);
            return true;
        }
        // The menu goes first, so what the item opens takes the focus.
        self.close_flyout(false);
        if let Some(target) = item_target(item) {
            self.request_launch(target, LaunchRequest::open(target));
            return true;
        }
        if let Some(elevated) = shell_elevated(item) {
            self.open_shell(TerminalChoice::Automatic, elevated);
            return true;
        }
        match (item, item_action(item)) {
            (QuickLinkItem::Search, _) => {
                if let Some((window, anchor)) = self.start_anchor(opened_on) {
                    self.open_start(StartSource::Bar { window, anchor });
                }
            }
            (_, Some(power @ (QuickAction::ShutDown | QuickAction::Restart))) => {
                if let Some(run) = start_power(&power_run(power, shifted)) {
                    self.run_power(run);
                }
            }
            (_, Some(quick)) => self.dispatch_action(WidgetAction::RunQuickAction(quick)),
            (_, None) => {}
        }
        true
    }
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::{item_action, item_target, power_run, shell_elevated};
    use crate::app::power_command::{power_args, start_power};
    use crate::ui::{LINK_ROWS, QuickAction, QuickLinkItem, StartRun};

    #[test]
    fn every_item_opens_something_and_none_two_things() {
        for row in LINK_ROWS {
            let item = row.item;
            let kinds = [
                item_target(item).is_some(),
                item_action(item).is_some(),
                shell_elevated(item).is_some(),
                matches!(item, QuickLinkItem::Search | QuickLinkItem::ShutDownOrSignOut),
            ];
            assert_eq!(kinds.iter().filter(|kind| **kind).count(), 1, "{item:?}");
        }
        for target in LINK_ROWS.iter().filter_map(|row| item_target(row.item)) {
            assert!(target.starts_with("ms-settings:") || target.starts_with("%SystemRoot%\\System32\\"), "{target}");
        }
    }

    #[test]
    fn only_the_admin_rows_open_a_shell_as_administrator() {
        for row in LINK_ROWS {
            let admin = matches!(row.label.key(), "winx.terminal_admin" | "winx.powershell_admin");
            let shell = matches!(row.label.key(), "winx.terminal" | "winx.powershell");
            let expected = (admin || shell).then_some(admin);
            assert_eq!(shell_elevated(row.item), expected, "{}", row.label.key());
        }
    }

    #[test]
    fn shift_on_a_power_item_names_windows_other_way_and_only_there() {
        let run = |item, shifted| start_power(&power_run(item_action(item).expect("an action"), shifted));
        let shut_down = run(QuickLinkItem::ShutDown, true).expect("power");
        assert_eq!(power_args(shut_down, true), Some(vec!["/s", "/t", "0"]), "a full shutdown");
        let restart = run(QuickLinkItem::Restart, true).expect("power");
        assert_eq!(power_args(restart, true), Some(vec!["/r", "/o", "/t", "0"]));
        let plain = run(QuickLinkItem::ShutDown, false).expect("power");
        assert_eq!(power_args(plain, true), Some(vec!["/s", "/hybrid", "/t", "0"]));
        assert_eq!(run(QuickLinkItem::Sleep, true), None, "Sleep ignores Shift");
        assert_eq!(item_action(QuickLinkItem::SignOut), Some(QuickAction::SignOut));
        assert_eq!(power_run(QuickAction::SignOut, true), StartRun::ShiftedPower(QuickAction::SignOut));
        assert_eq!(start_power(&power_run(QuickAction::SignOut, true)), None, "sign out is never a power run");
    }
}
