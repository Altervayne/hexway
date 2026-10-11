//! What a window list surface holds, row by row, and where each row sits: the
//! picker's windows ending with "New window", a menu's actions with their
//! separators, reasons and inline confirm, and the overflow list's apps with
//! their windows under them. Rows of windows scroll by whole rows past twelve.

// -- Crate Imports --
use crate::render::LogicalRect;
use crate::ui::copy::Phrase;
use crate::ui::start::IconOf;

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
const SEPARATOR: f32 = 9.0;
/// What a confirming row grows by.
pub(super) const CONFIRM_EXTRA: f32 = 40.0;
/// The panel's inner padding, and the most window rows shown at once.
pub(super) const PADDING: f32 = 8.0;
pub(super) const MOST_ROWS_SHOWN: usize = 12;

/// What a menu row does.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MenuAction {
    NewWindow,
    PinToBar,
    UnpinFromBar,
    PinToStart,
    /// The icon Hexway shows for the app, wherever it shows it.
    AppIcon,
    CloseWindow,
    /// Asks first when it would close two or more windows.
    CloseAll,
    /// A hive's menu: bring it forward in its mode, or in the other once.
    BringForward,
    BringForwardOther,
    PutBack,
    SaveArrangement,
    EditHive,
    DeleteHive,
    HiveIcon,
    /// A window's menu: make a hive of it, or of the windows the capture
    /// panel ticks; add the window the menu showed (`window`, by handle bits,
    /// of the process `process`) to the hive whose button key is `hive`, or
    /// take it out of that hive.
    NewHiveFromWindow,
    NewHiveFromOpen,
    AddToHive {
        hive: u64,
        window: isize,
        process: u32,
    },
    RemoveFromHive {
        hive: u64,
        window: isize,
        process: u32,
    },
    /// A hive card's: open the installed app of the closed member whose key
    /// within the hive is this, or pick the window a guessed one is.
    OpenMember(u64),
    PickMember(u64),
    /// The bar's menu: Task Manager, Hexway's settings, moving the bar.
    OpenTaskManager,
    OpenHexwaySettings,
    MoveBar,
    /// A hive of every window on the bar's screen.
    HiveAllOnScreen,
    /// The capture panel's and the naming popover's own buttons.
    CreateHive,
    Done,
    Cancel,
}

/// One row.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum FlyoutRow {
    /// A window: its id, its own icon and its app's, initial and title,
    /// whether it is active, not responding, and closable from here.
    Window {
        id: u64,
        own_icon: Option<IconOf>,
        icon: Option<IconOf>,
        initial: char,
        title: String,
        active: bool,
        hung: bool,
        closable: bool,
    },
    /// An app in the overflow list: its slot, icon, name and window count,
    /// and whether it wants attention.
    App {
        slot: u64,
        icon: Option<IconOf>,
        initial: char,
        name: String,
        windows: usize,
        attention: bool,
    },
    /// Launch the app again.
    NewWindow { slot: u64 },
    /// A tip's one line of text.
    Tip { text: String },
    Action {
        action: MenuAction,
        label: String,
        /// Why it is disabled, shown under it; a row with a note does nothing.
        note: Option<String>,
        separated: bool,
        /// The question it asks before it acts, if it asks: a phrase, so a
        /// name in it trims to fit.
        confirm: Option<Phrase>,
    },
    /// A panel's title, and what it says beside it.
    Heading { text: String, detail: String },
    /// The name being typed; `fresh` while all of it is selected, so the
    /// first key replaces it.
    Name { text: String, fresh: bool },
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
            | (FlyoutRow::Name { .. }, FlyoutRow::Name { .. })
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
    /// lines it adds.
    fn heights(&self, confirming: bool, first: bool) -> (f32, f32) {
        match self {
            FlyoutRow::NewWindow { .. } => (NEW_WINDOW_GAP, NEW_WINDOW_ROW),
            FlyoutRow::Tip { .. } => (0.0, TIP_ROW),
            FlyoutRow::Action {
                note, separated, ..
            } => {
                let before = if *separated && !first { SEPARATOR } else { 0.0 };
                let height = if note.is_some() { NOTE_ROW } else { ROW };
                (
                    before,
                    height + if confirming { CONFIRM_EXTRA } else { 0.0 },
                )
            }
            FlyoutRow::Swatches { colors, more, .. } => {
                (0.0, super::form_input::swatches_height(colors.len(), *more))
            }
            FlyoutRow::Heading { .. } | FlyoutRow::Name { .. } => (0.0, FORM_ROW),
            FlyoutRow::Check { .. } => (0.0, CHECK_ROW),
            FlyoutRow::Note { .. } | FlyoutRow::Member { .. } => (0.0, LINE_ROW),
            FlyoutRow::Miniature(_) => (0.0, super::card_miniature::MINIATURE_ROW),
            _ => (0.0, ROW),
        }
    }
}

/// Each shown row's index and box, in panel DIPs, for a panel `width` wide
/// with rows scrolled by `scroll`, the row `confirming` grown, and each row
/// taller by the wrapped lines `extra` gives it.
pub(super) fn row_boxes(
    rows: &[FlyoutRow],
    width: f32,
    scroll: usize,
    confirming: Option<usize>,
    extra: &dyn Fn(usize) -> f32,
) -> Vec<(usize, LogicalRect)> {
    let mut boxes = Vec::with_capacity(rows.len());
    let mut y = PADDING;
    let mut scrolled = 0;
    let mut shown_scrolling = 0;
    for (index, row) in rows.iter().enumerate() {
        if row.scrolls() {
            if scrolled < scroll {
                scrolled += 1;
                continue;
            }
            if shown_scrolling == MOST_ROWS_SHOWN {
                continue;
            }
            shown_scrolling += 1;
        }
        let (before, height) = row.heights(confirming == Some(index), boxes.is_empty());
        let height = height + extra(index);
        y += before;
        boxes.push((
            index,
            LogicalRect {
                left: PADDING,
                top: y,
                right: width - PADDING,
                bottom: y + height,
            },
        ));
        y += height;
    }
    boxes
}

/// The panel's height for its shown rows.
pub(super) fn panel_height(boxes: &[(usize, LogicalRect)]) -> f32 {
    boxes
        .last()
        .map_or(PADDING * 2.0, |(_, last)| last.bottom + PADDING)
}

/// How many rows scroll.
pub(super) fn scrolling_rows(rows: &[FlyoutRow]) -> usize {
    rows.iter().filter(|row| row.scrolls()).count()
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::{FlyoutRow, MOST_ROWS_SHOWN, ROW, panel_height, row_boxes};

    fn window(id: u64) -> FlyoutRow {
        FlyoutRow::Window {
            id,
            own_icon: None,
            icon: None,
            initial: 'A',
            title: format!("Window {id}"),
            active: false,
            hung: false,
            closable: true,
        }
    }

    #[test]
    fn rows_stack_and_the_new_window_row_closes_the_list() {
        let rows = vec![window(1), window(2), FlyoutRow::NewWindow { slot: 9 }];
        let boxes = row_boxes(&rows, 280.0, 0, None, &|_| 0.0);
        assert_eq!(boxes.len(), 3);
        assert_eq!(boxes[0].1.top, 8.0);
        assert_eq!(boxes[1].1.top, 8.0 + ROW);
        assert_eq!(boxes[2].1.top, 8.0 + 2.0 * ROW + 8.0);
        assert_eq!(panel_height(&boxes), 16.0 + 2.0 * 36.0 + 40.0);
    }

    #[test]
    fn past_twelve_windows_the_list_scrolls_by_whole_rows_and_keeps_new_window() {
        let mut rows: Vec<FlyoutRow> = (0..30).map(window).collect();
        rows.push(FlyoutRow::NewWindow { slot: 9 });
        let boxes = row_boxes(&rows, 280.0, 5, None, &|_| 0.0);
        assert_eq!(boxes.len(), MOST_ROWS_SHOWN + 1);
        assert_eq!(boxes[0].0, 5);
        assert_eq!(boxes.last().map(|(index, _)| *index), Some(30));
    }
}
