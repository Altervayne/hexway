//! Matching screen records to the screens connected now, one to one, in passes
//! of falling strength: maker, product and serial; then the device path; then
//! maker and product; then the position beside the main screen. Each pass
//! looks only at records and screens still unassigned, and assigns only where
//! a record and a screen match each other and nothing else, so two identical
//! monitors are told apart by their port or their place and never share a
//! record. Also the direction of one screen from another, which both the
//! position clue and a step's `left`, `right`, `above` and `below` read, and
//! which edge of a screen touches another, and which free edge a point is
//! nearest.
//! Pure: the screens come in as plain clues and rectangles.

// -- Crate Imports --
use super::screen_record::ScreenRecord;
use crate::config::docking::DockEdge;

// ############
// # Position #
// ############

/// Where a screen sits beside the main screen.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ScreenPosition {
    Main,
    Left,
    Right,
    Above,
    Below,
}

impl ScreenPosition {
    pub(in crate::config) fn parse(value: &str) -> Result<ScreenPosition, &'static str> {
        [
            ("main", ScreenPosition::Main),
            ("left", ScreenPosition::Left),
            ("right", ScreenPosition::Right),
            ("above", ScreenPosition::Above),
            ("below", ScreenPosition::Below),
        ]
        .into_iter()
        .find(|(token, _)| value.eq_ignore_ascii_case(token))
        .map(|(_, position)| position)
        .ok_or("main, left, right, above, or below")
    }
}

/// A screen's rectangle in physical pixels.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ScreenBox {
    pub left: i32,
    pub top: i32,
    pub right: i32,
    pub bottom: i32,
}

impl ScreenBox {
    fn center(self) -> (i64, i64) {
        (
            (i64::from(self.left) + i64::from(self.right)) / 2,
            (i64::from(self.top) + i64::from(self.bottom)) / 2,
        )
    }
}

/// Where `other` sits beside `main`, centre to centre, the longer axis
/// deciding.
pub fn position_of(main: ScreenBox, other: ScreenBox) -> ScreenPosition {
    let ((main_x, main_y), (x, y)) = (main.center(), other.center());
    let (across, down) = (x - main_x, y - main_y);
    match (across.abs() >= down.abs(), across, down) {
        (_, 0, 0) => ScreenPosition::Main,
        (true, across, _) if across < 0 => ScreenPosition::Left,
        (true, _, _) => ScreenPosition::Right,
        (false, _, down) if down < 0 => ScreenPosition::Above,
        (false, _, _) => ScreenPosition::Below,
    }
}

/// The screen nearest `main` in `direction`, by index, centre to centre.
pub fn nearest_toward(
    main: ScreenBox,
    screens: &[ScreenBox],
    direction: ScreenPosition,
) -> Option<usize> {
    let (main_x, main_y) = main.center();
    screens
        .iter()
        .enumerate()
        .filter(|(_, screen)| position_of(main, **screen) == direction)
        .min_by_key(|(_, screen)| {
            let (x, y) = screen.center();
            (x - main_x).pow(2) + (y - main_y).pow(2)
        })
        .map(|(index, _)| index)
}

/// The screen whose side lies along `edge` of `screens[index]` for more than
/// half its length: the pointer crosses that edge instead of stopping on it,
/// so a bar there cannot be flung to.
pub fn touching_screen(screens: &[ScreenBox], index: usize, edge: DockEdge) -> Option<usize> {
    let screen = screens.get(index)?;
    let overlap = |start: i32, end: i32, other_start: i32, other_end: i32| {
        (end.min(other_end) - start.max(other_start)).max(0)
    };
    screens.iter().enumerate().find_map(|(other_index, other)| {
        if other_index == index {
            return None;
        }
        let (shared, length) = match edge {
            DockEdge::Left if other.right == screen.left => (
                overlap(screen.top, screen.bottom, other.top, other.bottom),
                screen.bottom - screen.top,
            ),
            DockEdge::Right if other.left == screen.right => (
                overlap(screen.top, screen.bottom, other.top, other.bottom),
                screen.bottom - screen.top,
            ),
            DockEdge::Top if other.bottom == screen.top => (
                overlap(screen.left, screen.right, other.left, other.right),
                screen.right - screen.left,
            ),
            DockEdge::Bottom if other.top == screen.bottom => (
                overlap(screen.left, screen.right, other.left, other.right),
                screen.right - screen.left,
            ),
            _ => return None,
        };
        (shared * 2 > length).then_some(other_index)
    })
}

/// The edge of `screens[index]` that the point (`x`, `y`) lies nearest,
/// among those no other screen touches. `None` when every edge is touched.
pub fn nearest_open_edge(screens: &[ScreenBox], index: usize, x: i32, y: i32) -> Option<DockEdge> {
    let screen = screens.get(index)?;
    let distance = |edge: DockEdge| match edge {
        DockEdge::Top => (y - screen.top).abs(),
        DockEdge::Bottom => (screen.bottom - y).abs(),
        DockEdge::Left => (x - screen.left).abs(),
        DockEdge::Right => (screen.right - x).abs(),
    };
    [DockEdge::Bottom, DockEdge::Top, DockEdge::Left, DockEdge::Right]
        .into_iter()
        .filter(|edge| touching_screen(screens, index, *edge).is_none())
        .min_by_key(|edge| distance(*edge))
}

// ############
// # Matching #
// ############

/// A connected screen's clues.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ConnectedScreen {
    pub device_path: Option<String>,
    pub manufacturer: Option<String>,
    pub product: Option<String>,
    pub serial_number: Option<u32>,
    pub serial_text: Option<String>,
    pub position: Option<ScreenPosition>,
}

/// Each record matched to a connected screen, as (record, screen) indexes.
pub fn match_screens(records: &[ScreenRecord], screens: &[ConnectedScreen]) -> Vec<(usize, usize)> {
    let passes: [fn(&ScreenRecord, &ConnectedScreen) -> bool; 4] = [
        |record, screen| {
            same_maker_and_product(record, screen)
                && (both(&record.serial_number, &screen.serial_number)
                    || both(&record.serial_text, &screen.serial_text))
        },
        |record, screen| {
            record
                .device_path
                .as_deref()
                .zip(screen.device_path.as_deref())
                .is_some_and(|(stored, connected)| stored.eq_ignore_ascii_case(connected))
        },
        same_maker_and_product,
        |record, screen| both(&record.position, &screen.position),
    ];
    let mut pairs: Vec<(usize, usize)> = Vec::new();
    for pass in passes {
        let free_records: Vec<usize> = (0..records.len())
            .filter(|record| !pairs.iter().any(|(paired, _)| paired == record))
            .collect();
        let free_screens: Vec<usize> = (0..screens.len())
            .filter(|screen| !pairs.iter().any(|(_, paired)| paired == screen))
            .collect();
        for &record in &free_records {
            let candidates: Vec<usize> = free_screens
                .iter()
                .copied()
                .filter(|screen| pass(&records[record], &screens[*screen]))
                .collect();
            let [screen] = candidates[..] else {
                continue;
            };
            let rivals = free_records
                .iter()
                .filter(|other| pass(&records[**other], &screens[screen]))
                .count();
            if rivals == 1 {
                pairs.push((record, screen));
            }
        }
    }
    pairs
}

fn same_maker_and_product(record: &ScreenRecord, screen: &ConnectedScreen) -> bool {
    both(&record.manufacturer, &screen.manufacturer) && both(&record.product, &screen.product)
}

/// Both sides hold a value, and it is the same.
fn both<Value: PartialEq>(first: &Option<Value>, second: &Option<Value>) -> bool {
    first.is_some() && first == second
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::{
        ConnectedScreen, ScreenBox, ScreenPosition, match_screens, nearest_open_edge,
        nearest_toward, position_of, touching_screen,
    };
    use crate::config::DockEdge;
    use crate::config::screens::ScreenRecord;

    fn dell(serial: Option<u32>, path: &str) -> ConnectedScreen {
        ConnectedScreen {
            device_path: Some(path.to_owned()),
            manufacturer: Some("DEL".to_owned()),
            product: Some("A0B4".to_owned()),
            serial_number: serial,
            serial_text: None,
            position: None,
        }
    }

    fn record(id: &str, screen: &ConnectedScreen) -> ScreenRecord {
        ScreenRecord {
            id: id.to_owned(),
            device_path: screen.device_path.clone(),
            manufacturer: screen.manufacturer.clone(),
            product: screen.product.clone(),
            serial_number: screen.serial_number,
            serial_text: None,
            name: None,
            position: screen.position,
        }
    }

    #[test]
    fn serials_match_across_ports_and_two_records_never_share_a_screen() {
        let screens = [dell(Some(1), "\\\\?\\A"), dell(Some(2), "\\\\?\\B")];
        let moved = [
            record("one", &dell(Some(2), "\\\\?\\A")),
            record("two", &dell(Some(1), "\\\\?\\B")),
        ];
        assert_eq!(match_screens(&moved, &screens), [(0, 1), (1, 0)]);
    }

    #[test]
    fn identical_monitors_with_no_serial_are_told_apart_by_port_then_never_guessed() {
        let screens = [dell(None, "\\\\?\\A"), dell(None, "\\\\?\\B")];
        let records = [record("b", &screens[1]), record("a", &screens[0])];
        assert_eq!(match_screens(&records, &screens), [(0, 1), (1, 0)]);
        let replugged = [dell(None, "\\\\?\\C"), dell(None, "\\\\?\\D")];
        assert!(
            match_screens(&records, &replugged).is_empty(),
            "maker and product fit both: no guess"
        );
    }

    #[test]
    fn position_breaks_the_last_tie() {
        let mut left = dell(None, "\\\\?\\C");
        left.position = Some(ScreenPosition::Left);
        let mut main = dell(None, "\\\\?\\D");
        main.position = Some(ScreenPosition::Main);
        let mut stored = record("x", &dell(None, "\\\\?\\Z"));
        stored.position = Some(ScreenPosition::Left);
        assert_eq!(match_screens(&[stored], &[main, left]), [(0, 1)]);
    }

    #[test]
    fn directions_read_centre_to_centre_with_the_longer_axis_deciding() {
        let main = ScreenBox {
            left: 0,
            top: 0,
            right: 1920,
            bottom: 1080,
        };
        let left = ScreenBox {
            left: -2560,
            top: -200,
            right: 0,
            bottom: 1240,
        };
        let above = ScreenBox {
            left: 200,
            top: -1080,
            right: 2120,
            bottom: 0,
        };
        assert_eq!(position_of(main, main), ScreenPosition::Main);
        assert_eq!(position_of(main, left), ScreenPosition::Left);
        assert_eq!(position_of(main, above), ScreenPosition::Above);
        let far_left = ScreenBox {
            left: -5120,
            top: 0,
            right: -2560,
            bottom: 1440,
        };
        let screens = [main, far_left, left, above];
        assert_eq!(
            nearest_toward(main, &screens, ScreenPosition::Left),
            Some(2)
        );
        assert_eq!(nearest_toward(main, &screens, ScreenPosition::Below), None);
    }

    #[test]
    fn a_screen_two_records_fit_goes_to_neither() {
        let screen = dell(None, "\\\\?\\A");
        let mut first = record("one", &dell(None, "\\\\?\\Y"));
        let mut second = record("two", &dell(None, "\\\\?\\Z"));
        first.device_path = None;
        second.device_path = None;
        assert!(match_screens(&[first, second], &[screen]).is_empty());
    }

    #[test]
    fn a_screen_as_far_across_as_down_counts_as_beside() {
        let main = ScreenBox {
            left: 0,
            top: 0,
            right: 200,
            bottom: 200,
        };
        let corner = ScreenBox {
            left: -200,
            top: -200,
            right: 0,
            bottom: 0,
        };
        assert_eq!(position_of(main, corner), ScreenPosition::Left);
    }

    #[test]
    fn an_edge_touches_a_neighbour_only_along_more_than_half_of_it() {
        let screens = [
            screen_box(0, 0, 1920, 1080),
            screen_box(1920, 0, 3840, 1080),
            screen_box(0, -1080, 600, 0),
        ];
        assert_eq!(touching_screen(&screens, 0, DockEdge::Right), Some(1));
        assert_eq!(touching_screen(&screens, 1, DockEdge::Left), Some(0));
        assert_eq!(touching_screen(&screens, 0, DockEdge::Top), None, "a third of it");
        assert_eq!(touching_screen(&screens, 0, DockEdge::Bottom), None);
        assert_eq!(touching_screen(&screens, 2, DockEdge::Bottom), Some(0));
    }

    #[test]
    fn an_edge_shared_for_exactly_half_its_length_is_open_and_sides_matter() {
        let screens = [
            screen_box(0, 0, 1920, 1080),
            screen_box(1920, 540, 3840, 1620),
            screen_box(0, -1080, 1920, 0),
        ];
        assert_eq!(touching_screen(&screens, 0, DockEdge::Right), None, "exactly half");
        assert_eq!(touching_screen(&screens, 0, DockEdge::Top), Some(2));
        assert_eq!(touching_screen(&screens, 2, DockEdge::Top), None, "nothing above it");
        assert_eq!(touching_screen(&screens, 2, DockEdge::Bottom), Some(0));
    }

    #[test]
    fn the_nearest_open_edge_skips_an_edge_a_neighbour_touches() {
        let screens = [screen_box(0, 0, 1920, 1080), screen_box(1920, 0, 3840, 1080)];
        assert_eq!(nearest_open_edge(&screens, 0, 960, 1000), Some(DockEdge::Bottom));
        assert_eq!(nearest_open_edge(&screens, 0, 40, 540), Some(DockEdge::Left));
        assert_eq!(nearest_open_edge(&screens, 0, 960, 30), Some(DockEdge::Top));
        assert_eq!(
            nearest_open_edge(&screens, 0, 1900, 600),
            Some(DockEdge::Bottom),
            "the right edge leads to the other screen"
        );
        assert_eq!(nearest_open_edge(&screens, 0, 2500, 100), Some(DockEdge::Top));
        assert_eq!(nearest_open_edge(&screens, 5, 0, 0), None);
    }

    fn screen_box(left: i32, top: i32, right: i32, bottom: i32) -> ScreenBox {
        ScreenBox {
            left,
            top,
            right,
            bottom,
        }
    }
}
