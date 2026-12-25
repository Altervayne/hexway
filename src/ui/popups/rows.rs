//! What a window list surface holds, row by row, and how tall each row is:
//! the picker's windows ending with "New window", a menu's actions with their
//! separators, reasons and inline confirm, a jump list's rows under its app's
//! header, and the overflow list's apps with their windows under them. Rows
//! of windows scroll by whole rows past twelve. Where each row sits is
//! `row_boxes`.

// -- Crate Imports --
use crate::ui::bar::SlotBadge;
use crate::ui::copy::{Access, Phrase};
use crate::ui::start::IconOf;
use super::card_toolbar::WindowCard;
use super::menu_action::MenuAction;
use super::name_field::NameField;

/// A window row's height, and a menu row's.
pub(super) const ROW: f32 = 36.0;
/// A row that says why it is disabled.
pub(super) const NOTE_ROW: f32 = 52.0;
/// The "New window" row, below an 8 DIP gap.
pub(super) const NEW_WINDOW_ROW: f32 = 32.0;
const NEW_WINDOW_GAP: f32 = 8.0;
/// A tip's line, between the panel's padding.
const TIP_ROW: f32 = 12.0;
/// A form row: a heading, the name field, the colours; a window to tick;
/// a line of text or a hive member.
pub(super) const FORM_ROW: f32 = 40.0;
pub(super) const CHECK_ROW: f32 = 32.0;
pub(super) const LINE_ROW: f32 = 28.0;
/// A menu separator's height.
pub(super) const SEPARATOR: f32 = 9.0;
/// A jump list's heading, and the first row's, its words in the lower 20.
pub(super) const CATEGORY_ROW: f32 = 28.0;
pub(super) const FIRST_CATEGORY_ROW: f32 = 24.0;
/// The row naming the app over its jump list.
pub(super) const JUMP_HEADER_ROW: f32 = 32.0;
/// The app's well: 4 in from the panel's sides and round its rows, and the
/// gap between it and the menu's own rows.
pub(super) const WELL_INSET: f32 = 4.0;
pub(super) const BLOCK_GAP: f32 = 8.0;
/// What a confirming row grows by.
pub(super) const CONFIRM_EXTRA: f32 = 40.0;
/// The panel's inner padding, and the most window rows shown at once.
pub(super) const PADDING: f32 = 8.0;
pub(super) const MOST_ROWS_SHOWN: usize = 12;

/// How a surface's rows sit: a menu row's height, the most scrolling rows
/// shown at once, and whether its menu rows scroll too, as a menu taller
/// than its screen's room does.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct RowLook {
    pub(super) row: f32,
    pub(super) most_shown: usize,
    pub(super) actions_scroll: bool,
}

impl RowLook {
    /// Rows of every surface but a short one's menu.
    pub(super) const LIST: RowLook = RowLook {
        row: ROW,
        most_shown: MOST_ROWS_SHOWN,
        actions_scroll: false,
    };

    /// Whether `row` scrolls here.
    pub(super) fn scrolls(self, row: &FlyoutRow) -> bool {
        row.scrolls() || (self.actions_scroll && matches!(row, FlyoutRow::Action { .. }))
    }
}

/// One row.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum FlyoutRow {
    /// A window: its id, its own icon and its app's, initial and title,
    /// whether it is active, not responding, and closable from here, its
    /// app's badges on it, and its card's overlay words and toolbar.
    Window {
        id: u64,
        own_icon: Option<IconOf>,
        icon: Option<IconOf>,
        initial: char,
        title: String,
        active: bool,
        hung: bool,
        closable: bool,
        badge: SlotBadge,
        /// What its preview card carries beside its badges.
        card: WindowCard,
    },
    /// An app in the overflow list: its slot, icon, name and window count,
    /// whether it wants attention, whether its one window stopped
    /// responding, and its badges.
    App {
        slot: u64,
        icon: Option<IconOf>,
        initial: char,
        name: String,
        windows: usize,
        attention: bool,
        hung: bool,
        badge: SlotBadge,
    },
    /// Launch the app again.
    NewWindow { slot: u64 },
    /// A tip's one line of text.
    Tip { text: String },
    Action {
        action: MenuAction,
        label: String,
        /// Why it is disabled, shown under it, or empty with nothing to show; a
        /// row with a note does nothing.
        note: Option<String>,
        separated: bool,
        /// The question it asks before it acts, if it asks: a phrase, so a
        /// name in it trims to fit.
        confirm: Option<Phrase>,
        /// The letter that chooses it, underlined where the label shows it.
        access: Option<Access>,
    },
    /// A panel's title, and what it says beside it.
    Heading { text: String, detail: String },
    /// The name being typed.
    Name(NameField),
    /// A window to tick, by id; one Hexway cannot arrange says why and
    /// cannot be ticked.
    Check {
        id: u64,
        icon: Option<IconOf>,
        initial: char,
        title: String,
        ticked: bool,
        reason: Option<String>,
    },
    /// Object colours to choose from, by name, and the one chosen; `more`
    /// is whether every colour shows, `None` when there are no more than
    /// fit at first.
    Swatches {
        colors: Vec<String>,
        chosen: Option<usize>,
        more: Option<bool>,
    },
    /// "Minimizes others" or "On top".
    Mode { only_this: bool },
    /// The app over its jump list, by its name and its button's icon: never
    /// chosen.
    JumpHeader { name: String, icon: Option<IconOf> },
    /// A jump list's heading over its section: never chosen.
    Category { text: String },
    /// A line of quiet text.
    Note { text: String },
    /// A hive's member on its card: open or not, and what is worth saying.
    Member {
        icon: Option<IconOf>,
        initial: char,
        title: String,
        open: bool,
        note: Option<String>,
    },
    /// A hive's screens and its members' zones, on its card.
    Miniature(super::card_miniature::CardMiniature),
    /// The capture panel's windows on other screens, `count` of them: open,
    /// their rows follow it; folded, they wait in `folded`.
    Section { count: usize, open: bool, folded: Vec<FlyoutRow> },
}

impl FlyoutRow {
    /// A name field holding `text`, all of it selected, so the first key
    /// replaces it.
    pub fn name(text: &str) -> FlyoutRow {
        FlyoutRow::Name(NameField::new(text))
    }

    /// Whether `other` is this row as it reads now: the same window, app,
    /// launch or action, whatever its title, count or marks say.
    pub(super) fn is_same_row(&self, other: &FlyoutRow) -> bool {
        match (self, other) {
            (FlyoutRow::Window { id, .. }, FlyoutRow::Window { id: other, .. }) => id == other,
            (FlyoutRow::App { slot, .. }, FlyoutRow::App { slot: other, .. })
            | (FlyoutRow::NewWindow { slot }, FlyoutRow::NewWindow { slot: other }) => {
                slot == other
            }
            (FlyoutRow::Action { action, .. }, FlyoutRow::Action { action: other, .. }) => {
                action == other
            }
            (FlyoutRow::Check { id, .. }, FlyoutRow::Check { id: other, .. }) => id == other,
            (FlyoutRow::Tip { .. }, FlyoutRow::Tip { .. })
            | (FlyoutRow::Name(_), FlyoutRow::Name(_))
            | (FlyoutRow::Swatches { .. }, FlyoutRow::Swatches { .. })
            | (FlyoutRow::Mode { .. }, FlyoutRow::Mode { .. }) => true,
            _ => false,
        }
    }

    /// Whether the mark can rest on the row.
    pub(super) fn is_selectable(&self) -> bool {
        !matches!(
            self,
            FlyoutRow::Action { note: Some(_), .. }
                | FlyoutRow::Tip { .. }
                | FlyoutRow::Heading { .. }
                | FlyoutRow::JumpHeader { .. }
                | FlyoutRow::Category { .. }
                | FlyoutRow::Note { .. }
                | FlyoutRow::Member { .. }
                | FlyoutRow::Miniature(_)
                | FlyoutRow::Check {
                    reason: Some(_),
                    ..
                }
        )
    }

    pub(super) fn scrolls(&self) -> bool {
        matches!(
            self,
            FlyoutRow::Window { .. }
                | FlyoutRow::App { .. }
                | FlyoutRow::Check { .. }
                | FlyoutRow::Section { .. }
        )
    }

    /// The row's own height, and the room before it, before any wrapped
    /// lines it adds; a menu row is `row` high.
    pub(super) fn heights(&self, confirming: bool, first: bool, row: f32) -> (f32, f32) {
        match self {
            FlyoutRow::NewWindow { .. } => (NEW_WINDOW_GAP, NEW_WINDOW_ROW),
            FlyoutRow::Tip { .. } => (0.0, TIP_ROW),
            FlyoutRow::Action {
                note, separated, ..
            } => {
                let before = if *separated && !first { SEPARATOR } else { 0.0 };
                let noted = note.as_ref().is_some_and(|note| !note.is_empty());
                let height = if noted { NOTE_ROW - ROW + row } else { row };
                (
                    before,
                    height + if confirming { CONFIRM_EXTRA } else { 0.0 },
                )
            }
            FlyoutRow::Swatches { colors, more, .. } => {
                (0.0, super::form_input::swatches_height(colors.len(), *more))
            }
            FlyoutRow::Heading { .. } | FlyoutRow::Name(_) => (0.0, FORM_ROW),
            FlyoutRow::Check { .. } => (0.0, CHECK_ROW),
            FlyoutRow::JumpHeader { .. } => (0.0, JUMP_HEADER_ROW),
            FlyoutRow::Category { .. } => (0.0, if first { FIRST_CATEGORY_ROW } else { CATEGORY_ROW }),
            FlyoutRow::Note { .. } | FlyoutRow::Member { .. } => (0.0, LINE_ROW),
            FlyoutRow::Miniature(_) => (0.0, super::card_miniature::MINIATURE_ROW),
            _ => (0.0, ROW),
        }
    }

    /// Whether the row is one of a jump list's own, which sit in the app's
    /// well: its header, a heading, an item or a "more" row.
    pub(super) fn in_well(&self) -> bool {
        matches!(
            self,
            FlyoutRow::JumpHeader { .. }
                | FlyoutRow::Category { .. }
                | FlyoutRow::Action { action: MenuAction::JumpItem(_) | MenuAction::JumpMore(_), .. }
        )
    }
}

/// How many rows scroll, as `look` has them.
pub(super) fn scrolling_rows(rows: &[FlyoutRow], look: RowLook) -> usize {
    rows.iter().filter(|row| look.scrolls(row)).count()
}
