//! The drag rest: which button or Wide row a drag point lands on, when the
//! wait starts over or stops, and which window a rested drag brings forward.

#[cfg(test)]
mod tests {
    use crate::app::state::drag_hover::{
        DwellChange, DwellSpot, button_under, dwell_change, dwell_window,
    };
    use crate::platform::{PhysicalPoint, ScreenRectangle};
    use crate::ui::WindowButtonHit;

    const BAR: ScreenRectangle = ScreenRectangle {
        left: 1920,
        top: 1040,
        right: 3840,
        bottom: 1080,
    };

    #[test]
    fn a_drag_point_is_found_relative_to_the_bar_and_a_button_or_a_row_counts() {
        let mut asked = None;
        let spot = button_under(PhysicalPoint { x: 2000, y: 1050 }, BAR, |relative| {
            asked = Some(relative);
            Some(WindowButtonHit::Slot(7))
        });
        assert_eq!(
            spot,
            Some(DwellSpot {
                slot: 7,
                window: None
            })
        );
        assert_eq!(asked, Some(PhysicalPoint { x: 80, y: 10 }));
        let point = PhysicalPoint { x: 2000, y: 1050 };
        assert_eq!(
            button_under(point, BAR, |_| Some(WindowButtonHit::Child {
                slot: 7,
                window: 3
            })),
            Some(DwellSpot {
                slot: 7,
                window: Some(3)
            }),
            "a Wide bar's window row"
        );
        for other in [WindowButtonHit::Overflow, WindowButtonHit::NewWindow(7)] {
            assert_eq!(button_under(point, BAR, |_| Some(other)), None);
        }
        assert_eq!(
            button_under(point, BAR, |_| None),
            None,
            "the bar's empty space"
        );
    }

    #[test]
    fn the_wait_runs_on_in_place_starts_over_on_a_new_button_and_stops_off_one() {
        assert_eq!(dwell_change(&Some(4), &Some(4)), DwellChange::Same);
        assert_eq!(dwell_change(&None::<u64>, &None), DwellChange::Same);
        assert_eq!(dwell_change(&None, &Some(4)), DwellChange::Restart);
        assert_eq!(dwell_change(&Some(4), &Some(5)), DwellChange::Restart);
        assert_eq!(dwell_change(&Some(4), &None), DwellChange::Stop);
    }

    #[test]
    fn a_rested_drag_raises_the_latest_window_or_its_row_and_never_a_hive() {
        let windows = [("old", 1, 3), ("latest", 2, 9), ("middle", 3, 5)];
        assert_eq!(dwell_window(false, None, windows), Some("latest"));
        assert_eq!(dwell_window(false, Some(3), windows), Some("middle"));
        assert_eq!(
            dwell_window(false, Some(8), windows),
            None,
            "a row whose window went raises nothing"
        );
        assert_eq!(dwell_window(true, None, windows), None);
        assert_eq!(
            dwell_window(false, None, Vec::<(&str, isize, u64)>::new()),
            None
        );
    }
}
