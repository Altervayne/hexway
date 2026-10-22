//! Where a tab panel's parts sit, in Start's DIPs, from the box its cells
//! take: the well (the recessed tray of the shown tab's tiles, half the
//! gutter past the cells on every side, under the strip's row), and the
//! strip of pills above it, 28 tall, each as wide as its name needs (48 to
//! 160), 8 apart from the well's left edge. The pills that do not fit fold
//! into the "More tabs" button after the last one shown, which keeps a place
//! for the shown tab always; in edit mode the strip also keeps room for "+"
//! and the remove button's corner.

// -- Crate Imports --
use crate::render::LogicalRect;

/// A pill's height, and its top below the panel's.
pub(in crate::ui::start) const PILL_HEIGHT: f32 = 28.0;
const PILL_TOP: f32 = 8.0;
const PILL_GAP: f32 = 8.0;
/// A pill's room for its name: its padding each side, and its bounds.
const PILL_PADDING: f32 = 12.0;
const PILL_LEAST: f32 = 48.0;
const PILL_MOST: f32 = 160.0;
/// The strip's band, answering the pointer, from the panel's top.
pub(in crate::ui::start) const STRIP_BAND: f32 = 44.0;
/// How far the well reaches past the cells: half the gutter.
const WELL_BLEED: f32 = 4.0;
/// In edit mode: "+" and the remove button's corner.
const PLUS_SIDE: f32 = 28.0;
const BADGE_ROOM: f32 = 24.0;
/// The "More tabs" button: its count, a gap, the chevron, its padding.
const MORE_PADDING: f32 = 10.0;
const MORE_GAP: f32 = 4.0;
const CHEVRON: f32 = 12.0;
const MORE_LEAST: f32 = 36.0;

/// A tab panel's parts.
#[derive(Clone, Debug, PartialEq)]
pub(in crate::ui::start) struct Strip {
    /// The box the panel's cells take.
    pub(in crate::ui::start) panel: LogicalRect,
    pub(in crate::ui::start) well: LogicalRect,
    /// The strip's band, as wide as the well.
    pub(in crate::ui::start) band: LogicalRect,
    /// The pills shown, each with its tab's place.
    pub(in crate::ui::start) pills: Vec<(usize, LogicalRect)>,
    /// "More tabs", and the tabs folded into it, in order.
    pub(in crate::ui::start) more: Option<(LogicalRect, Vec<usize>)>,
    /// "+", in edit mode.
    pub(in crate::ui::start) plus: Option<LogicalRect>,
}

impl Strip {
    /// The pill of tab `tab`, while it shows.
    pub(in crate::ui::start) fn pill(&self, tab: usize) -> Option<LogicalRect> {
        self.pills.iter().find(|(index, _)| *index == tab).map(|(_, rect)| *rect)
    }
}

/// A pill's width for a name `text_width` wide.
pub(in crate::ui::start) fn pill_width(text_width: f32) -> f32 {
    (text_width + PILL_PADDING * 2.0).ceil().clamp(PILL_LEAST, PILL_MOST)
}

/// "More tabs"'s width for a count `count_width` wide.
pub(in crate::ui::start) fn more_width(count_width: f32) -> f32 {
    (MORE_PADDING + count_width + MORE_GAP + CHEVRON + MORE_PADDING).ceil().max(MORE_LEAST)
}

/// Where the chevron sits in "More tabs" at `more`, after a count
/// `count_width` wide.
pub(in crate::ui::start) fn chevron_box(more: LogicalRect, count_width: f32) -> LogicalRect {
    let left = more.left + MORE_PADDING + count_width + MORE_GAP;
    let top = more.top + (PILL_HEIGHT - CHEVRON) / 2.0;
    LogicalRect {
        left,
        top,
        right: left + CHEVRON,
        bottom: top + CHEVRON,
    }
}

/// The well of a panel whose cells take `panel`.
pub(in crate::ui::start) fn well_of(panel: LogicalRect) -> LogicalRect {
    LogicalRect {
        left: panel.left - WELL_BLEED,
        top: panel.top + STRIP_BAND,
        right: panel.right + WELL_BLEED,
        bottom: panel.bottom + WELL_BLEED,
    }
}

/// Lay out a panel whose cells take `panel`, its pills `widths` wide in tab
/// order, tab `shown` showing; `more` gives "More tabs"'s width for a count.
pub(in crate::ui::start) fn layout_strip(
    panel: LogicalRect,
    widths: &[f32],
    shown: usize,
    editing: bool,
    more: &dyn Fn(usize) -> f32,
) -> Strip {
    let well = well_of(panel);
    let available = well.width() - if editing { PILL_GAP + PLUS_SIDE + BADGE_ROOM } else { 0.0 };
    let span = |indexes: &[usize]| -> f32 {
        indexes.iter().map(|index| widths[*index]).sum::<f32>() + PILL_GAP * indexes.len().saturating_sub(1) as f32
    };
    let all: Vec<usize> = (0..widths.len()).collect();
    let mut visible = all.clone();
    let mut folded = Vec::new();
    let mut more_room = 0.0;
    if span(&all) > available {
        let fits = |indexes: &[usize], room: f32| {
            let gap = if indexes.is_empty() { 0.0 } else { PILL_GAP };
            span(indexes) + gap + room <= available
        };
        // Twice: the count "More tabs" shows sets its width, which sets the count.
        for _ in 0..2 {
            more_room = more((widths.len() - visible.len()).max(1));
            visible.clear();
            for index in 0..widths.len() {
                let mut tried = visible.clone();
                tried.push(index);
                if !fits(&tried, more_room) {
                    break;
                }
                visible = tried;
            }
            if !visible.contains(&shown) {
                while let Some(last) = visible.len().checked_sub(1) {
                    let mut tried = visible[..last].to_vec();
                    tried.push(shown);
                    if fits(&tried, more_room) {
                        break;
                    }
                    visible.pop();
                }
                match visible.last_mut() {
                    Some(last) => *last = shown,
                    None => visible.push(shown),
                }
            }
        }
        folded = all.iter().copied().filter(|index| !visible.contains(index)).collect();
        more_room = more(folded.len());
    }
    let top = panel.top + PILL_TOP;
    let at = |left: f32, width: f32| LogicalRect {
        left,
        top,
        right: left + width,
        bottom: top + PILL_HEIGHT,
    };
    let mut left = well.left;
    let mut pills = Vec::with_capacity(visible.len());
    for index in visible {
        pills.push((index, at(left, widths[index])));
        left += widths[index] + PILL_GAP;
    }
    let more = (!folded.is_empty()).then(|| {
        let rect = at(left, more_room);
        left += more_room + PILL_GAP;
        (rect, folded)
    });
    let plus = editing.then(|| at(left, PLUS_SIDE));
    Strip {
        panel,
        well,
        band: LogicalRect {
            left: well.left,
            top: panel.top,
            right: well.right,
            bottom: panel.top + STRIP_BAND,
        },
        pills,
        more,
        plus,
    }
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::{layout_strip, pill_width, well_of};
    use crate::render::LogicalRect;

    /// A panel `columns` cells wide at the grid's top-left.
    fn panel(columns: f32, rows: f32) -> LogicalRect {
        LogicalRect {
            left: 16.0,
            top: 144.0,
            right: 16.0 + columns * 48.0 - 8.0,
            bottom: 144.0 + rows * 48.0 - 8.0,
        }
    }

    fn more(count: usize) -> f32 {
        if count >= 10 { 46.0 } else { 40.0 }
    }

    #[test]
    fn the_well_takes_half_the_gutter_round_the_cells_under_the_strip() {
        let well = well_of(panel(12.0, 5.0));
        assert_eq!((well.left, well.top, well.right, well.bottom), (12.0, 188.0, 588.0, 380.0));
        assert_eq!(pill_width(10.0), 48.0, "the least");
        assert_eq!(pill_width(500.0), 160.0, "the most");
    }

    #[test]
    fn every_pill_fits_a_wide_panel_and_none_folds() {
        let strip = layout_strip(panel(12.0, 5.0), &[64.0, 112.0, 104.0], 0, false, &more);
        let lefts: Vec<f32> = strip.pills.iter().map(|(_, pill)| pill.left).collect();
        assert_eq!(lefts, [12.0, 84.0, 204.0]);
        assert!(strip.more.is_none() && strip.plus.is_none());
        assert_eq!(strip.pills[0].1.top, 152.0);
    }

    #[test]
    fn what_does_not_fit_folds_into_more_tabs_and_the_shown_tab_keeps_a_place() {
        // A 6 x 4 panel: 288 DIP of well.
        let widths = [64.0, 112.0, 104.0, 60.0];
        let strip = layout_strip(panel(6.0, 4.0), &widths, 0, false, &more);
        let shown: Vec<usize> = strip.pills.iter().map(|(index, _)| *index).collect();
        assert_eq!(shown, [0, 1]);
        assert_eq!(strip.more.as_ref().map(|(_, folded)| folded.clone()), Some(vec![2, 3]));
        let picked = layout_strip(panel(6.0, 4.0), &widths, 3, false, &more);
        let shown: Vec<usize> = picked.pills.iter().map(|(index, _)| *index).collect();
        assert!(shown.contains(&3), "{shown:?}");
        let right = picked.more.as_ref().map_or(0.0, |(rect, _)| rect.right);
        assert!(right <= well_of(panel(6.0, 4.0)).right);
    }

    #[test]
    fn edit_mode_keeps_room_for_plus_and_the_remove_button() {
        let strip = layout_strip(panel(6.0, 4.0), &[64.0, 112.0, 104.0], 2, true, &more);
        let plus = strip.plus.expect("plus in edit mode");
        assert!(plus.right + 24.0 <= strip.well.right + 0.5, "{plus:?}");
        assert!(strip.pills.iter().any(|(index, _)| *index == 2));
        let one = layout_strip(panel(4.0, 3.0), &[160.0], 0, true, &more);
        assert_eq!(one.pills.len(), 1, "a lone tab always shows");
    }
}
