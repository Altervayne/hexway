//! A row of Start's menus: its label and glyph, what it does (or why it is
//! off), a check, a separator above it, and the keys that do the same. A row
//! can open a cascade of rows of its own beside its menu, and can be one of
//! an app's jump list well.

// -- Crate Imports --
use super::super::drag::Spot;
use super::super::side::SideLanding;
use super::super::{StartAction, StartRun, Target};
use super::NameSubject;
use crate::config::{LayoutEdit, SideEdit};
use crate::render::Glyph;
use crate::ui::controls::TextCommand;
use crate::ui::start::IconOf;

/// What a menu row does.
#[derive(Clone, Debug, PartialEq)]
pub(in crate::ui::start) enum MenuAction {
    /// What a click on that control does.
    Activate(Target),
    /// Open the group at that spot, in edit mode too, where a click on it
    /// only focuses it.
    OpenGroup(Spot),
    Edit(LayoutEdit),
    /// A change that cannot be taken back with one click: it asks first.
    ConfirmEdit {
        edit: LayoutEdit,
        verb: String,
        question: String,
    },
    Rename(NameSubject),
    Run(StartRun),
    /// The image picker for a tile: on the page or in a tab, or in the
    /// group there.
    Picture {
        spot: Spot,
        folder_index: Option<usize>,
    },
    EnterEdit,
    LeaveEdit,
    /// Turn Lock Start layout on or off.
    LockLayout(bool),
    /// Hand the application this action as it is.
    Request(StartAction),
    /// One of the account menu's rows.
    Account(super::super::account::AccountRow),
    /// An action that ends the session: it asks first, armed after the
    /// double-click time when a click opened it.
    ConfirmQuick {
        action: crate::ui::widget::QuickAction,
        verb: String,
        question: String,
    },
    /// A text field's menu row: what its keys do, to the field it opened on.
    Text(TextCommand),
    /// Open these rows as a cascade beside the menu.
    Cascade(Vec<MenuRow>),
    /// Change the side panel, the keyboard's focus landing where `landing`
    /// says once it shows the change.
    Side {
        edit: SideEdit,
        landing: Option<SideLanding>,
    },
    /// Open the menu of this side panel item instead.
    ItemMenu(Target),
}

/// The text field a menu opened on.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(in crate::ui::start) enum MenuField {
    Name,
    Query,
}

/// One row: its label and glyph, what it does (`None`: shown, but off), a
/// line saying why when it is off, a check, a separator above it, the keys
/// that do the same, at its end, and what it is in an app's jump list well.
#[derive(Clone, Debug, PartialEq)]
pub(in crate::ui::start) struct MenuRow {
    pub(in crate::ui::start) label: String,
    pub(in crate::ui::start) glyph: Option<&'static Glyph>,
    pub(in crate::ui::start) action: Option<MenuAction>,
    pub(in crate::ui::start) note: Option<String>,
    pub(in crate::ui::start) checked: bool,
    pub(in crate::ui::start) separated: bool,
    pub(in crate::ui::start) chord: Option<String>,
    pub(in crate::ui::start) well: Option<WellRow>,
}

/// A row of an app's jump list well: the header naming the app with its
/// icon, a heading over a section, an item with its own icon and the
/// choices its right-click or the menu key opens (none but for a recent or
/// frequent one), and a section's "{count} more", which opens its rest.
#[derive(Clone, Debug, PartialEq)]
pub(in crate::ui::start) enum WellRow {
    Header(Option<IconOf>),
    Caption,
    Item { icon: Option<IconOf>, choices: Vec<MenuRow> },
    More,
}

impl MenuRow {
    pub(in crate::ui::start) fn new(
        label: &str,
        glyph: Option<&'static Glyph>,
        action: MenuAction,
    ) -> MenuRow {
        MenuRow::maybe(label, glyph, Some(action))
    }

    /// A row that is shown off when it has nothing to do.
    pub(in crate::ui::start) fn maybe(label: &str, glyph: Option<&'static Glyph>, action: Option<MenuAction>) -> MenuRow {
        MenuRow {
            label: label.to_owned(),
            glyph,
            action,
            note: None,
            checked: false,
            separated: false,
            chord: None,
            well: None,
        }
    }

    /// A row choosing one of several values: checked, and doing nothing,
    /// when it names the current one.
    pub(in crate::ui::start) fn choice(label: &str, action: MenuAction, current: bool) -> MenuRow {
        MenuRow {
            label: label.to_owned(),
            glyph: None,
            action: (!current).then_some(action),
            note: None,
            checked: current,
            separated: false,
            chord: None,
            well: None,
        }
    }

    /// The same row, as `well` in an app's jump list well.
    pub(in crate::ui::start) fn in_well(self, well: WellRow) -> MenuRow {
        MenuRow { well: Some(well), ..self }
    }

    /// Whether the mark can rest on the row: anything but a well's header
    /// and headings.
    pub(in crate::ui::start) fn is_selectable(&self) -> bool {
        !matches!(self.well, Some(WellRow::Header(_) | WellRow::Caption))
    }

    pub(in crate::ui::start) fn separated(self) -> MenuRow {
        MenuRow {
            separated: true,
            ..self
        }
    }

    /// The same row, shown but off.
    pub(in crate::ui::start) fn off(self) -> MenuRow {
        MenuRow { action: None, ..self }
    }

    /// Whether the row opens a cascade.
    pub(in crate::ui::start) fn opens_cascade(&self) -> bool {
        matches!(self.action, Some(MenuAction::Cascade(_)))
    }
}
