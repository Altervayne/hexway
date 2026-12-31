//! Where a chip stands on a screen with a dock: centred above it, clear of
//! its grown icons, of Start while Start is open, and of the chips nearer the
//! dock, which go by one order: a question before a passing line. All in
//! physical pixels.

// -- Crate Imports --
use super::chip_place::overlaps;
use crate::platform::ScreenRectangle;
use crate::render::DpiScale;
use crate::ui::DOCK_REACH;

/// What a chip over a dock says, from the one nearest the dock upwards.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub(super) enum ChipRank {
    /// Keep Hexway as the taskbar, or bring Windows' back.
    Trial,
    /// Keep a change, or revert it.
    Keep,
    /// A run that paused and waits for an answer.
    RunQuestion,
    /// The update's card.
    UpdateCard,
    /// The bar a screen just got.
    NewScreen,
    /// How to bring a hidden bar back.
    PopOut,
    /// What version runs now, after an update.
    UpdateLine,
    /// What a run says as it goes by.
    RunLine,
}

impl ChipRank {
    /// The order chips are placed in: each one over those before it.
    pub(super) const ORDER: [ChipRank; 8] = {
        use ChipRank::*;
        [Trial, Keep, RunQuestion, UpdateCard, NewScreen, PopOut, UpdateLine, RunLine]
    };
}

/// A chip's window of `size` over the dock whose place on screen is `band`,
/// inside `work_area`: centred on the dock, above its icons at their largest,
/// over the chips `below` it and an open `start`. Where the column over the
/// dock reaches the screen's top, it starts another beside what is in the
/// way, after it, then before it.
pub(super) fn chip_above_dock(
    (band, scale): (ScreenRectangle, DpiScale),
    work_area: ScreenRectangle,
    (width, height): (i32, i32),
    start: Option<ScreenRectangle>,
    below: &[ScreenRectangle],
) -> ScreenRectangle {
    let rightmost = (work_area.right - width).max(work_area.left);
    let at = |left: i32, bottom: i32| {
        let left = left.clamp(work_area.left, rightmost);
        let top = (bottom - height).max(work_area.top);
        ScreenRectangle { left, top, right: left + width, bottom: top + height }
    };
    let foot = band.bottom - scale.logical_to_physical(DOCK_REACH);
    let taken: Vec<ScreenRectangle> = below.iter().copied().chain(start).collect();
    let mut columns = vec![(band.left + band.right) / 2 - width / 2];
    let mut tried = 0;
    while tried < columns.len() {
        let (left, mut bottom) = (columns[tried], foot);
        loop {
            let placed = at(left, bottom);
            let Some(under) = taken.iter().find(|under| overlaps(**under, placed)) else {
                return placed;
            };
            if under.top - height < work_area.top {
                let beside = [under.right, under.left - width];
                let new = beside.into_iter().filter(|left| *left >= work_area.left && *left <= rightmost);
                let new: Vec<i32> = new.filter(|left| !columns.contains(left)).collect();
                columns.extend(new);
                break;
            }
            bottom = under.top;
        }
        tried += 1;
    }
    // No room anywhere: low over the dock, on top of the rest.
    at(columns[0], foot)
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::{ChipRank, chip_above_dock};
    use crate::app::state::chip_place::overlaps;
    use crate::platform::ScreenRectangle;
    use crate::render::DpiScale;

    fn rectangle(left: i32, top: i32, right: i32, bottom: i32) -> ScreenRectangle {
        ScreenRectangle { left, top, right, bottom }
    }

    /// A screen with its dock: the dock's place, its scale and the work area,
    /// the whole screen under a dock that hides.
    fn screen(left: i32, (width, height): (i32, i32), dpi: u32, hides: bool) -> ((ScreenRectangle, DpiScale), ScreenRectangle) {
        let scale = DpiScale::from_dots_per_inch(dpi);
        let band = rectangle(left, height - scale.logical_to_physical(64.0), left + width, height);
        let work = rectangle(left, 0, left + width, if hides { height } else { band.top });
        ((band, scale), work)
    }

    #[test]
    fn a_question_stands_nearest_the_dock_and_a_passing_line_over_it_at_any_scale() {
        for (left, dpi, hides) in [(0, 96, false), (0, 96, true), (1920, 144, false), (-2560, 168, true)] {
            let (dock, work) = screen(left, (2560, 1440), dpi, hides);
            let scaled = |length: f32| dock.1.logical_to_physical(length);
            let (question, line) = ((scaled(460.0), scaled(64.0)), (scaled(300.0), scaled(48.0)));
            let asked = chip_above_dock(dock, work, question, None, &[]);
            assert_eq!(asked.bottom, 1440 - scaled(94.0), "over the dock's place, hidden or not, at {dpi}");
            assert_eq!(asked.left, left + 1280 - question.0 / 2);
            let said = chip_above_dock(dock, work, line, None, &[asked]);
            assert_eq!((said.bottom, said.left), (asked.top, left + 1280 - line.0 / 2), "at {dpi}");

            let start = rectangle(left + 900, 1440 - scaled(600.0), left + 1660, 1440 - scaled(72.0));
            let asked = chip_above_dock(dock, work, question, Some(start), &[]);
            let said = chip_above_dock(dock, work, line, Some(start), &[asked]);
            assert_eq!(asked.bottom, start.top, "over an open Start at {dpi}");
            assert!(!overlaps(asked, start) && !overlaps(said, start) && !overlaps(said, asked));
            assert_eq!(said.bottom, asked.top);

            let tall = rectangle(start.left, work.top + 4, start.right, start.bottom);
            let asked = chip_above_dock(dock, work, question, Some(tall), &[]);
            let said = chip_above_dock(dock, work, line, Some(tall), &[asked]);
            assert!(!overlaps(asked, tall) && !overlaps(said, tall) && !overlaps(said, asked), "beside a tall Start at {dpi}");
        }
    }

    #[test]
    fn a_chip_on_another_screen_takes_no_room() {
        let (dock, work) = screen(0, (1920, 1080), 96, false);
        let (other, other_work) = screen(1920, (2560, 1440), 144, false);
        let first = chip_above_dock(dock, work, (400, 60), None, &[]);
        let second = chip_above_dock(other, other_work, (600, 90), None, &[first]);
        assert_eq!(second, chip_above_dock(other, other_work, (600, 90), None, &[]));
    }

    #[test]
    fn a_stack_too_tall_for_the_screen_goes_on_beside_itself_never_over_its_top() {
        let (dock, work) = screen(0, (1366, 768), 96, false);
        let mut placed: Vec<ScreenRectangle> = Vec::new();
        for _ in 0..10 {
            let next = chip_above_dock(dock, work, (380, 180), None, &placed);
            assert!(next.top >= work.top && next.left >= work.left && next.right <= work.right, "{next:?}");
            assert!(placed.len() >= 9 || placed.iter().all(|under| !overlaps(*under, next)), "{} {next:?}", placed.len());
            placed.push(next);
        }
        assert_eq!(placed[1].bottom, placed[0].top, "upwards first");
        assert!(placed.iter().any(|chip| chip.left >= placed[0].right), "then another column");
    }

    #[test]
    fn questions_come_before_lines() {
        use ChipRank::*;
        assert!(ChipRank::ORDER.is_sorted());
        assert_eq!(ChipRank::ORDER, [Trial, Keep, RunQuestion, UpdateCard, NewScreen, PopOut, UpdateLine, RunLine]);
    }

    #[test]
    fn every_chip_that_asks_or_says_is_placed_by_the_one_stack() {
        let spot = include_str!("run_chip/chip_spot.rs");
        assert!(spot.contains("chip_above_dock(") && spot.contains("says_a_message()"));
        assert!(include_str!("screens/notice_window.rs").contains("chip_above_dock("));
        let card = include_str!("update/card_window.rs");
        let spot = include_str!("update/card_spot.rs");
        assert!(spot.contains("chip_above_dock(") && card.contains("self.stand_chips();"));
        for (name, source) in [
            ("start_lifecycle.rs", include_str!("start_lifecycle.rs")),
            ("start_close.rs", include_str!("start_close.rs")),
            ("start_refit.rs", include_str!("start_refit.rs")),
            ("takeover_chip.rs", include_str!("takeover/takeover_chip.rs")),
            ("guard_chip.rs", include_str!("screens/guard_chip.rs")),
            ("new_screen_notice.rs", include_str!("screens/new_screen_notice.rs")),
            ("first_line.rs", include_str!("pop_out/first_line.rs")),
            ("for_good.rs", include_str!("surface_exit/for_good.rs")),
        ] {
            assert!(source.contains("self.stand_chips()"), "{name}");
        }
        assert!(include_str!("screens/move_bar_chip.rs").contains("&self.bars, None)"), "Move bar's stays by its bar");
    }
}
