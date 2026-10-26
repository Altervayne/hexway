//! The Quick Link menu, a copy of Windows 11's (Win+X): its items in
//! Windows' order and groups, each with Windows' own access key, and "Shut
//! down or sign out" opening its list as a submenu. Mobility Center shows only
//! with a battery, Hibernate only where Windows offers it, and Terminal's two
//! rows name Windows PowerShell where Windows Terminal is not installed, as
//! Windows does; a row that cannot act says why. One table holds every row,
//! for the builder and the catalog's tests alike.

// -- Crate Imports --
use super::menu_action::MenuAction;
use super::rows::FlyoutRow;
use crate::locale::{AccessKey, Catalog, TextKey};
use crate::ui::copy::Phrase;
use crate::ui::start::{OffReason, PowerRows};

/// One of the menu's items.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum QuickLinkItem {
    InstalledApps,
    MobilityCenter,
    PowerOptions,
    EventViewer,
    System,
    DeviceManager,
    NetworkConnections,
    DiskManagement,
    ComputerManagement,
    Terminal,
    TerminalAdmin,
    TaskManager,
    Settings,
    FileExplorer,
    Search,
    Run,
    /// Opens the list of the five below.
    ShutDownOrSignOut,
    Desktop,
    SignOut,
    Sleep,
    Hibernate,
    ShutDown,
    Restart,
}

impl QuickLinkItem {
    /// The question it asks before it acts, if it asks.
    fn question(self) -> Option<TextKey> {
        match self {
            QuickLinkItem::SignOut => Some(TextKey::new("action.sign_out_question")),
            QuickLinkItem::ShutDown => Some(TextKey::new("action.shut_down_question")),
            QuickLinkItem::Restart => Some(TextKey::new("action.restart_question")),
            _ => None,
        }
    }

    /// What its confirm's button says, for an item that asks first.
    pub fn verb(self) -> Option<TextKey> {
        match self {
            QuickLinkItem::SignOut => Some(TextKey::new("action.sign_out")),
            QuickLinkItem::ShutDown => Some(TextKey::new("action.shut_down")),
            QuickLinkItem::Restart => Some(TextKey::new("action.restart")),
            _ => None,
        }
    }

    /// The question it asks with Shift held, naming Windows' other way: a
    /// full shutdown, or a restart to advanced startup; none for an item
    /// Shift does not change.
    pub fn shifted_question(self) -> Option<TextKey> {
        match self {
            QuickLinkItem::ShutDown => Some(TextKey::new("action.shut_down_full_question")),
            QuickLinkItem::Restart => Some(TextKey::new("action.restart_recovery_question")),
            _ => None,
        }
    }
}

/// Which list a row is in: the menu's own, or the one "Shut down or sign
/// out" opens.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum QuickLinkScope {
    Top,
    Power,
}

/// When a row shows.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LinkCondition {
    Always,
    WithBattery,
    WithTerminal,
    /// In place of a `WithTerminal` row, with that row's key.
    WithoutTerminal,
    WithHibernate,
}

/// What the menu knows of the PC as it opens.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct QuickLinkFacts {
    pub battery: bool,
    /// Windows Terminal is installed, so Terminal opens it.
    pub windows_terminal: bool,
    /// Sleep, off with its reason where it cannot run, and Hibernate.
    pub power: PowerRows,
    pub sign_out: Option<OffReason>,
}

impl LinkCondition {
    fn shows(self, facts: &QuickLinkFacts) -> bool {
        match self {
            LinkCondition::Always => true,
            LinkCondition::WithBattery => facts.battery,
            LinkCondition::WithTerminal => facts.windows_terminal,
            LinkCondition::WithoutTerminal => !facts.windows_terminal,
            LinkCondition::WithHibernate => facts.power.hibernate,
        }
    }
}

/// One row: the item, its label and key, its list, when it shows, and
/// whether a line parts it from the row before.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct LinkRow {
    pub item: QuickLinkItem,
    pub label: AccessKey,
    pub scope: QuickLinkScope,
    pub shown: LinkCondition,
    pub separated: bool,
}

/// A row of the menu's own list.
const fn top(item: QuickLinkItem, label: AccessKey, shown: LinkCondition, separated: bool) -> LinkRow {
    LinkRow { item, label, scope: QuickLinkScope::Top, shown, separated }
}

/// A row of the power list.
const fn power(item: QuickLinkItem, label: AccessKey, shown: LinkCondition) -> LinkRow {
    LinkRow { item, label, scope: QuickLinkScope::Power, shown, separated: false }
}

/// Every row, in Windows' order.
pub const LINK_ROWS: [LinkRow; 25] = [
    top(QuickLinkItem::InstalledApps, AccessKey::new("winx.installed_apps"), LinkCondition::Always, false),
    top(QuickLinkItem::MobilityCenter, AccessKey::new("winx.mobility_center"), LinkCondition::WithBattery, false),
    top(QuickLinkItem::PowerOptions, AccessKey::new("winx.power_options"), LinkCondition::Always, false),
    top(QuickLinkItem::EventViewer, AccessKey::new("winx.event_viewer"), LinkCondition::Always, false),
    top(QuickLinkItem::System, AccessKey::new("winx.system"), LinkCondition::Always, false),
    top(QuickLinkItem::DeviceManager, AccessKey::new("winx.device_manager"), LinkCondition::Always, false),
    top(QuickLinkItem::NetworkConnections, AccessKey::new("winx.network_connections"), LinkCondition::Always, false),
    top(QuickLinkItem::DiskManagement, AccessKey::new("winx.disk_management"), LinkCondition::Always, false),
    top(QuickLinkItem::ComputerManagement, AccessKey::new("winx.computer_management"), LinkCondition::Always, false),
    top(QuickLinkItem::Terminal, AccessKey::new("winx.terminal"), LinkCondition::WithTerminal, false),
    top(QuickLinkItem::Terminal, AccessKey::new("winx.powershell"), LinkCondition::WithoutTerminal, false),
    top(QuickLinkItem::TerminalAdmin, AccessKey::new("winx.terminal_admin"), LinkCondition::WithTerminal, false),
    top(QuickLinkItem::TerminalAdmin, AccessKey::new("winx.powershell_admin"), LinkCondition::WithoutTerminal, false),
    top(QuickLinkItem::TaskManager, AccessKey::new("winx.task_manager"), LinkCondition::Always, true),
    top(QuickLinkItem::Settings, AccessKey::new("winx.settings"), LinkCondition::Always, false),
    top(QuickLinkItem::FileExplorer, AccessKey::new("winx.file_explorer"), LinkCondition::Always, false),
    top(QuickLinkItem::Search, AccessKey::new("winx.search"), LinkCondition::Always, false),
    top(QuickLinkItem::Run, AccessKey::new("winx.run"), LinkCondition::Always, false),
    top(QuickLinkItem::ShutDownOrSignOut, AccessKey::new("winx.shut_down_or_sign_out"), LinkCondition::Always, true),
    top(QuickLinkItem::Desktop, AccessKey::new("winx.desktop"), LinkCondition::Always, false),
    power(QuickLinkItem::SignOut, AccessKey::new("winx.sign_out"), LinkCondition::Always),
    power(QuickLinkItem::Sleep, AccessKey::new("winx.sleep"), LinkCondition::Always),
    power(QuickLinkItem::Hibernate, AccessKey::new("winx.hibernate"), LinkCondition::WithHibernate),
    power(QuickLinkItem::ShutDown, AccessKey::new("winx.shut_down"), LinkCondition::Always),
    power(QuickLinkItem::Restart, AccessKey::new("winx.restart"), LinkCondition::Always),
];

/// The rows of the list `scope` as the PC's `facts` show them, in
/// `catalog`'s words.
pub fn quick_link_rows(scope: QuickLinkScope, facts: &QuickLinkFacts, catalog: &Catalog) -> Vec<FlyoutRow> {
    let off = |reason: Option<OffReason>| reason.map(|reason| catalog.text(reason.note()).to_owned());
    LINK_ROWS
        .iter()
        .filter(|row| row.scope == scope && row.shown.shows(facts))
        .map(|row| {
            let label = catalog.access_label(row.label);
            let note = match row.item {
                QuickLinkItem::Sleep => off(facts.power.sleep),
                QuickLinkItem::SignOut => off(facts.sign_out),
                _ => None,
            };
            FlyoutRow::Action {
                action: MenuAction::QuickLink(row.item),
                label: label.text().to_owned(),
                note,
                separated: row.separated,
                confirm: row.item.question().map(Phrase::new),
                access: label.access(),
            }
        })
        .collect()
}
