//! Where Start and its menu open from the dock: centred on the plate, slid
//! only as far as keeps the logo inside, at rest or grown.

// -- Crate Imports --
use super::lay_tests::{KEPT, LENGTHS, app, crowded, dock_spec, lay_again};
use crate::config::{BarForm, BarStyle, BarWidth, DockEdge, WindowButtons};
use crate::ui::bar::Bar;
use crate::ui::bar::layout_tests::{bar_size, spec};
use crate::ui::bar::window_list_pointer_tests::view;

#[test]
fn start_stays_centred_on_the_plate_as_the_row_grows_until_the_logo_would_leave_it() {
    let look = dock_spec(BarStyle::Premium);
    let start_width = crate::ui::start::START_SIZE.width;
    for length in LENGTHS {
        for count in [1, 4, 8, 40] {
            let mut bar = Bar::new(look, crate::locale::Catalog::english());
            bar.set_window_list(view((1..=count).map(|key| app(key, KEPT, 1)).collect(), WindowButtons::Icons));
            bar.bar_size = bar_size(&look, length, 1080.0);
            lay_again(&mut bar);
            let (plate, _) = bar.layout.dock_plate().expect("a plate");
            let button = bar.layout.elements[0].visual;
            let logo = (button.left + button.right) / 2.0;
            let left = bar.start_button_anchor().expect("Start").rect.left;
            let centred = (plate.left + plate.right - start_width) / 2.0;
            assert!(left <= logo - 24.0 + 0.01 && left + start_width >= logo + 24.0 - 0.01, "{length} {count}: the logo inside");
            if logo - 24.0 >= centred {
                assert!((left - centred).abs() < 0.01, "{length} {count}: centred, {left} for {centred}");
            } else {
                assert!((left - (logo - 24.0)).abs() < 0.01, "{length} {count}: slid no further than needed");
            }
        }
    }
}

#[test]
fn start_stands_off_the_plate_centred_on_it_and_its_menu_across_it() {
    let bar = crowded();
    let (plate, _) = bar.layout.dock_plate().expect("a plate");
    let anchor = bar.start_button_anchor().expect("a Start button");
    // A full row: centred, Start would leave the logo out, so it slides to it.
    let logo = bar.layout.elements[0].visual;
    let logo = (logo.left + logo.right) / 2.0;
    assert_eq!((anchor.rect.left, anchor.rect.top, anchor.seam_center), (logo - 24.0, plate.top - 8.0, None));
    // A panel in Start's place is not centred: it begins at the plate's start.
    let panel = bar.panel_anchor_for(400.0).expect("a place").rect;
    let button = bar.layout.elements[0].visual;
    assert_eq!((panel.left, panel.right, panel.top), (plate.left, button.right, plate.top - 8.0));
    assert_eq!(bar.start_menu_anchor(), Some(plate));
    assert_eq!(bar.ground_inset(), plate.top);
    let app = bar.layout.elements.iter().find(|element| element.path.item == 1).expect("an app");
    let over = bar.start_anchor(app.path).expect("an anchor").rect;
    assert_eq!((over.left, over.right, over.top), (app.visual.left, app.visual.right, plate.top - 8.0), "over its own button");
    assert_eq!(Bar::new(spec(DockEdge::Bottom, BarForm::Islands, BarStyle::Premium, 48.0, BarWidth::Slim), crate::locale::Catalog::english()).ground_inset(), 0.0);
}
