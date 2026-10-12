//! The hive forms on a window list surface: the capture panel's name and the
//! windows it ticks, and the naming popover's name, colour and mode. Typing
//! goes to the name field wherever the mark is; the first key replaces the
//! suggested name, all selected. A tick, a colour or a mode changes in place
//! and never acts: only the panel's own buttons do. The application reads
//! what the form holds when one of them is chosen.

// -- Crate Imports --
use super::flyout::WindowFlyout;
use super::menu_action::MenuAction;
use super::rows::{FORM_ROW, FlyoutRow};
use crate::render::{LogicalPoint, LogicalRect};
use crate::ui::copy::{CREATE_HIVE, TICK_A_WINDOW};

/// The longest name the field takes, in characters.
const LONGEST_NAME: usize = 40;
/// A swatch's size and the room between swatches, how many fit a line, and
/// how many show before "More".
const SWATCH_WIDTH: f32 = 24.0;
const SWATCH_HEIGHT: f32 = 21.0;
const SWATCH_GAP: f32 = 8.0;
const PER_LINE: usize = 7;
pub const FIRST_COLOURS: usize = 6;

/// How many colours show: the first ones while folded, else all.
pub(super) fn shown_swatches(count: usize, more: Option<bool>) -> usize {
    match more {
        Some(false) => count.min(FIRST_COLOURS),
        _ => count,
    }
}

/// The places a colour row lays out: its shown colours, then the "More"
/// cell when it has one.
fn slots(count: usize, more: Option<bool>) -> usize {
    shown_swatches(count, more) + usize::from(more.is_some())
}

/// A colour row's height: one line, and a line more for each further
/// seven places.
pub(super) fn swatches_height(count: usize, more: Option<bool>) -> f32 {
    let lines = slots(count, more).div_ceil(PER_LINE).max(1);
    FORM_ROW + (lines - 1) as f32 * (SWATCH_HEIGHT + SWATCH_GAP)
}

/// The box of the place at `index`, its line's middle `middle` below the top.
fn slot_box(row: LogicalRect, index: usize) -> LogicalRect {
    let left = row.left + 12.0 + (index % PER_LINE) as f32 * (SWATCH_WIDTH + SWATCH_GAP);
    let middle = row.top + FORM_ROW / 2.0 + (index / PER_LINE) as f32 * (SWATCH_HEIGHT + SWATCH_GAP);
    LogicalRect {
        left,
        top: middle - SWATCH_HEIGHT / 2.0,
        right: left + SWATCH_WIDTH,
        bottom: middle + SWATCH_HEIGHT / 2.0,
    }
}

/// Each shown swatch's box in a colour row's box.
pub(super) fn swatch_boxes(row: LogicalRect, count: usize, more: Option<bool>) -> Vec<LogicalRect> {
    (0..shown_swatches(count, more)).map(|index| slot_box(row, index)).collect()
}

/// The "More" or "Fewer" cell's box: the place after the shown colours, to
/// the row's end.
pub(super) fn more_box(row: LogicalRect, count: usize, more: Option<bool>) -> Option<LogicalRect> {
    more?;
    let place = slot_box(row, shown_swatches(count, more));
    Some(LogicalRect {
        right: row.right - 12.0,
        ..place
    })
}

/// A mode row's two halves: "Minimizes others", then "On top".
pub(super) fn mode_halves(row: LogicalRect) -> (LogicalRect, LogicalRect) {
    let middle = (row.top + row.bottom) / 2.0;
    let left = LogicalRect {
        left: row.left + 12.0,
        top: middle - 13.0,
        right: (row.left + row.right) / 2.0,
        bottom: middle + 13.0,
    };
    let right = LogicalRect {
        left: left.right,
        right: row.right - 12.0,
        ..left
    };
    (left, right)
}

impl WindowFlyout {
    /// The surface for the hive `id`: its naming popover.
    pub fn naming(mut self, id: &str) -> WindowFlyout {
        self.hive = Some(id.to_owned());
        self
    }

    /// The hive a naming popover or a hive card is for.
    pub fn hive(&self) -> Option<&str> {
        self.hive.as_deref()
    }


    /// Whether the row at `index` changes in place when chosen.
    pub(super) fn is_form_row(&self, index: usize) -> bool {
        matches!(
            self.rows.get(index),
            Some(
                FlyoutRow::Check { .. }
                    | FlyoutRow::Swatches { .. }
                    | FlyoutRow::Mode { .. }
                    | FlyoutRow::Section { .. }
            )
        )
    }

    /// Whether the marked row is a tick, a colour or a mode.
    pub(super) fn marks_form_choice(&self) -> bool {
        matches!(
            self.selected.and_then(|index| self.rows.get(index)),
            Some(
                FlyoutRow::Check { .. }
                    | FlyoutRow::Swatches { .. }
                    | FlyoutRow::Mode { .. }
                    | FlyoutRow::Section { .. }
            )
        )
    }

    /// Type `character` into the name field. Returns whether it changed.
    pub(super) fn type_character(&mut self, character: char) -> bool {
        let Some(FlyoutRow::Name { text, fresh }) = self
            .rows
            .iter_mut()
            .find(|row| matches!(row, FlyoutRow::Name { .. }))
        else {
            return false;
        };
        if *fresh {
            text.clear();
            *fresh = false;
        }
        if text.chars().count() >= LONGEST_NAME {
            return false;
        }
        text.push(character);
        true
    }

    /// Take a character off the name field, or clear it while it is all
    /// selected. Returns whether it changed.
    pub(super) fn erase_character(&mut self) -> bool {
        let Some(FlyoutRow::Name { text, fresh }) = self
            .rows
            .iter_mut()
            .find(|row| matches!(row, FlyoutRow::Name { .. }))
        else {
            return false;
        };
        let changed = if *fresh {
            !std::mem::take(text).is_empty()
        } else {
            text.pop().is_some()
        };
        *fresh = false;
        changed
    }

    /// Choose a form row at `index`, by the pointer at `position` or by
    /// Enter: tick or untick a window, pick a colour, switch the mode.
    /// Returns whether it changed.
    pub(super) fn choose_form_row(
        &mut self,
        index: usize,
        position: Option<LogicalPoint>,
        row_box: Option<LogicalRect>,
    ) -> bool {
        if matches!(self.rows.get(index), Some(FlyoutRow::Section { .. })) {
            return self.toggle_section(index);
        }
        let changed = match self.rows.get_mut(index) {
            Some(FlyoutRow::Check {
                ticked,
                reason: None,
                ..
            }) => {
                *ticked = !*ticked;
                true
            }
            Some(FlyoutRow::Swatches {
                colors,
                chosen,
                more,
            }) => {
                let toggles = position
                    .zip(row_box)
                    .zip(more_box(row_box.unwrap_or_default(), colors.len(), *more))
                    .is_some_and(|((position, _), cell)| cell.contains(position));
                if toggles {
                    *more = more.map(|shown| !shown);
                    self.recount();
                    return true;
                }
                let shown = shown_swatches(colors.len(), *more);
                let picked = match (position, row_box) {
                    (Some(position), Some(row)) => swatch_boxes(row, colors.len(), *more)
                        .iter()
                        .position(|swatch| swatch.contains(position)),
                    _ => Some(chosen.map_or(0, |at| (at + 1) % shown.max(1))),
                };
                match picked {
                    Some(at) if Some(at) != *chosen => {
                        *chosen = Some(at);
                        true
                    }
                    _ => false,
                }
            }
            Some(FlyoutRow::Mode { only_this }) => {
                let wanted = match (position, row_box) {
                    (Some(position), Some(row)) => mode_halves(row).0.contains(position),
                    _ => !*only_this,
                };
                let changed = wanted != *only_this;
                *only_this = wanted;
                changed
            }
            _ => false,
        };
        if changed {
            self.recount();
        }
        changed
    }

    /// The capture panel's Create button counts the ticked windows, and does
    /// nothing while none is.
    pub fn recount(&mut self) {
        let count = self.ticked().len();
        for row in &mut self.rows {
            if let FlyoutRow::Action {
                action: MenuAction::CreateHive,
                label,
                note,
                ..
            } = row
            {
                *label = self.catalog.count(CREATE_HIVE, count, []);
                *note = (count == 0).then(|| self.catalog.text(TICK_A_WINDOW).to_owned());
            }
        }
    }

    /// The name typed, trimmed.
    pub fn form_name(&self) -> Option<String> {
        self.rows.iter().find_map(|row| match row {
            FlyoutRow::Name { text, .. } => Some(text.trim().to_owned()),
            _ => None,
        })
    }

    /// The windows ticked, by id, in order.
    pub fn ticked(&self) -> Vec<u64> {
        self.rows
            .iter()
            .filter_map(|row| match row {
                FlyoutRow::Check {
                    id, ticked: true, ..
                } => Some(*id),
                _ => None,
            })
            .collect()
    }

    /// The colour chosen, by name.
    pub fn chosen_color(&self) -> Option<String> {
        self.rows.iter().find_map(|row| match row {
            FlyoutRow::Swatches { colors, chosen, .. } => chosen.and_then(|at| colors.get(at).cloned()),
            _ => None,
        })
    }

    /// Whether the mode chosen is "Only this hive".
    pub fn chosen_only_this(&self) -> Option<bool> {
        self.rows.iter().find_map(|row| match row {
            FlyoutRow::Mode { only_this } => Some(*only_this),
            _ => None,
        })
    }
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::super::flyout::{FlyoutKind, WindowFlyout};
    use super::super::flyout_events::{FlyoutChoice, FlyoutKey};
    use super::super::menu_action::MenuAction;
    use super::super::rows::FlyoutRow;
    use crate::config::BarStyle;
    use crate::locale::Catalog;

    fn panel() -> WindowFlyout {
        let check = |id: u64, reason: Option<&str>| FlyoutRow::Check {
            id,
            icon: None,
            initial: 'N',
            title: format!("Window {id}"),
            ticked: true,
            reason: reason.map(str::to_owned),
        };
        let rows = vec![
            FlyoutRow::Name {
                text: "Hive".to_owned(),
                fresh: true,
            },
            check(1, None),
            check(2, None),
            check(3, Some("Runs as administrator")),
            FlyoutRow::Swatches {
                colors: vec!["slate".to_owned(), "plum".to_owned()],
                chosen: Some(0),
                more: None,
            },
            FlyoutRow::Mode { only_this: true },
            FlyoutRow::Action {
                action: MenuAction::CreateHive,
                label: "Create (3)".to_owned(),
                note: None,
                separated: true,
                confirm: None,
            },
        ];
        WindowFlyout::new(
            FlyoutKind::Capture,
            rows,
            BarStyle::Premium,
            None,
            Catalog::english(),
        )
    }

    #[test]
    fn more_shows_every_colour_on_further_lines_and_fewer_folds_them_back() {
        use super::{FIRST_COLOURS, more_box, swatch_boxes, swatches_height};
        use crate::render::{LogicalPoint, LogicalRect};
        let row = LogicalRect {
            left: 0.0,
            top: 0.0,
            right: 260.0,
            bottom: 40.0,
        };
        assert_eq!(swatch_boxes(row, 15, Some(false)).len(), FIRST_COLOURS);
        assert_eq!(swatch_boxes(row, 15, Some(true)).len(), 15);
        assert_eq!(swatches_height(15, Some(false)), swatches_height(2, None));
        assert!(swatches_height(15, Some(true)) > swatches_height(15, Some(false)));
        assert_eq!(more_box(row, 2, None), None);
        let colors: Vec<String> = (0..15).map(|index| format!("#0000{index:02X}")).collect();
        let mut form = WindowFlyout::new(
            FlyoutKind::Naming,
            vec![FlyoutRow::Swatches {
                colors,
                chosen: Some(0),
                more: Some(false),
            }],
            BarStyle::Premium,
            None,
            Catalog::english(),
        );
        let cell = more_box(row, 15, Some(false)).expect("a More cell");
        let at = LogicalPoint {
            x: cell.left + 4.0,
            y: (cell.top + cell.bottom) / 2.0,
        };
        assert!(form.choose_form_row(0, Some(at), Some(row)));
        assert!(matches!(&form.rows[0], FlyoutRow::Swatches { more: Some(true), .. }));
        assert_eq!(form.chosen_color().as_deref(), Some("#000000"));
    }

    #[test]
    fn the_other_screens_fold_and_open_keeping_their_ticks() {
        let mut form = panel();
        let rows: Vec<FlyoutRow> = form.rows.drain(2..4).collect();
        form.rows.insert(
            2,
            FlyoutRow::Section {
                count: 2,
                open: false,
                folded: rows,
            },
        );
        let ticked_before = form.ticked();
        assert!(!ticked_before.contains(&2));
        assert!(form.choose_form_row(2, None, None));
        assert!(matches!(form.rows[3], FlyoutRow::Check { id: 2, .. }));
        assert!(form.ticked().contains(&2));
        assert!(form.choose_form_row(2, None, None));
        assert!(matches!(&form.rows[2], FlyoutRow::Section { open: false, folded, .. } if folded.len() == 2));
        assert_eq!(form.ticked(), ticked_before);
    }

    #[test]
    fn the_first_key_replaces_the_suggested_name_and_the_rest_add_to_it() {
        let mut form = panel();
        assert!(form.type_character('W'));
        assert!(form.type_character('r'));
        assert_eq!(form.form_name().as_deref(), Some("Wr"));
        assert!(form.erase_character());
        assert_eq!(form.form_name().as_deref(), Some("W"));
        let mut fresh = panel();
        assert!(fresh.erase_character());
        assert_eq!(fresh.form_name().as_deref(), Some(""));
    }

    #[test]
    fn enter_in_the_name_field_does_what_the_create_button_does() {
        let mut form = panel();
        assert!(form.type_character('W'));
        let outcome = form.on_key(FlyoutKey::Enter { repeat: false });
        assert_eq!(
            outcome.choice,
            Some(FlyoutChoice::Action(MenuAction::CreateHive))
        );
    }

    #[test]
    fn ticks_colours_and_modes_change_in_place_and_create_counts_the_ticks() {
        let mut form = panel();
        assert!(form.choose_form_row(1, None, None));
        assert_eq!(form.ticked(), [2, 3]);
        assert!(
            !form.choose_form_row(3, None, None),
            "a window that says why stays"
        );
        assert!(form.choose_form_row(2, None, None));
        assert_eq!(form.ticked(), [3]);
        assert!(matches!(
            &form.rows[6],
            FlyoutRow::Action { label, note: None, .. } if label == "Create (1)"
        ));
        assert!(form.choose_form_row(4, None, None));
        assert_eq!(form.chosen_color().as_deref(), Some("plum"));
        assert!(form.choose_form_row(5, None, None));
        assert_eq!(form.chosen_only_this(), Some(false));
    }

    #[test]
    fn space_on_a_marked_tick_changes_it_and_reaches_the_name_only_when_marked() {
        let mut form = panel();
        form.selected = Some(1);
        assert!(form.on_key(FlyoutKey::Character(' ')).redraw);
        assert_eq!(form.ticked(), [2, 3]);
        assert_eq!(form.form_name().as_deref(), Some("Hive"));
        form.selected = Some(0);
        form.on_key(FlyoutKey::Character(' '));
        assert!(matches!(&form.rows[0], FlyoutRow::Name { text, .. } if text == " "));
    }

    #[test]
    fn a_name_stops_at_forty_characters() {
        let mut form = panel();
        for _ in 0..40 {
            assert!(form.type_character('a'));
        }
        assert!(!form.type_character('b'));
        assert_eq!(form.form_name().map(|name| name.chars().count()), Some(40));
    }
}
