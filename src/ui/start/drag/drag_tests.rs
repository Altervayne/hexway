//! Realistic pointer paths through Start: presses, glides of 16 ms steps on an
//! injected clock, rests, releases, and the deadlines Start asks for fired as
//! their moments pass, with every edit committed through the model and the
//! layout handed back, as the application does. They pin the drag rules: a
//! tile aimed at from any side stays under the pointer, a tile dropped back on
//! its own folder changes nothing, the page-flip zones never sit over a tile,
//! a slow mouse click still launches, every cancel sends the tile home, and no
//! sequence of drags loses or duplicates a tile.

#[cfg(test)]
mod tests {
    use super::super::drag_harness::{Counter, Harness, centre, item_under, page_of, point};
    use crate::config::{LayoutEdit, PanelSide};
    use crate::render::LogicalRect;
    use crate::ui::start::geometry::StartGeometry;
    use crate::ui::start::{START_SIZE, StartAction, StartModifiers, StartPointerEvent, Target};

    #[test]
    fn a_slow_mouse_click_launches_and_a_finger_held_still_enters_edit_mode() {
        let mut harness = Harness::new(&page_of(4), false);
        harness.press(centre(1), false);
        harness.rest(900);
        assert!(
            !harness.start.arrange.editing,
            "a mouse never holds into edit mode"
        );
        harness.release(centre(1));
        assert!(matches!(harness.actions.as_slice(), [StartAction::Run(_)]));

        let mut touched = Harness::new(&page_of(4), false);
        touched.press(centre(1), true);
        touched.rest(650);
        assert!(
            touched.start.arrange.editing,
            "a finger held 600 ms enters edit mode"
        );
        touched.release(centre(1));
        assert!(
            touched.actions.is_empty(),
            "the hold does not launch on release"
        );
    }

    #[test]
    fn a_tile_aimed_at_from_any_side_never_slides_out_from_under_the_pointer() {
        let target = centre(7);
        let approaches = [
            point(target.x - 90.0, target.y),
            point(target.x + 90.0, target.y),
            point(target.x, target.y - 90.0),
            point(target.x, target.y + 90.0),
        ];
        for from in approaches {
            let mut harness = Harness::new(&page_of(12), true);
            harness.lift_to(centre(0), from);
            harness.rest(300);
            let before = item_under(&harness.start, target);
            harness.glide(from, target, 12);
            for _ in 0..40 {
                harness.tick();
                assert_eq!(
                    item_under(&harness.start, target),
                    before,
                    "from {from:?} the aimed tile stays under the pointer"
                );
            }
            let drag = harness.start.arrange.drag.as_ref().expect("still lifted");
            assert_eq!(
                drag.merge.map(|spot| spot.index),
                before,
                "resting on its middle arms the merge, from {from:?}"
            );
        }
    }

    #[test]
    fn a_tile_dropped_back_on_its_own_folder_changes_nothing() {
        let mut text = page_of(4);
        text.push_str(
            "[folder.f]\nparent = page.p1\norder = 5\nsize = medium\nname = Box\n\
             [tile.in1]\nparent = folder.f\norder = 1\nsize = medium\ntarget = app:In1!App\nlabel = In1\n\
             [tile.in2]\nparent = folder.f\norder = 2\nsize = medium\ntarget = app:In2!App\nlabel = In2\n",
        );
        let mut harness = Harness::new(&text, true);
        let folder = centre(4);
        harness.press(folder, false);
        harness.release(folder);
        assert!(
            harness.start.arrange.folder.is_none(),
            "a click in edit mode only focuses"
        );
        harness.start.open_folder(4);
        harness.refresh_hits();
        let inner = harness
            .start
            .folder_item_rect(0)
            .expect("the folder shows its tiles");
        let inner_centre = point(inner.left + 44.0, inner.top + 44.0);
        let before = harness.targets();
        harness.press(inner_centre, false);
        harness.move_to(point(inner_centre.x + 10.0, inner_centre.y));
        assert!(harness.start.arrange.drag.is_some());
        // Out of the panel, across the dimmed page, onto the folder's own middle.
        harness.glide(
            point(inner_centre.x + 10.0, inner_centre.y),
            point(300.0, 470.0),
            10,
        );
        harness.glide(point(300.0, 470.0), folder, 10);
        harness.rest(800);
        harness.release(folder);
        assert!(harness.edits.is_empty(), "{:?}", harness.edits);
        assert_eq!(harness.targets(), before);
        assert!(
            harness.start.arrange.flight.is_some(),
            "the tile flies home"
        );
    }

    #[test]
    fn the_page_flip_zones_never_sit_over_a_tile() {
        let geometry = StartGeometry::of(START_SIZE, PanelSide::Right);
        let body = geometry.body;
        let zones = [
            LogicalRect {
                left: -24.0,
                top: body.top,
                right: body.left,
                bottom: body.bottom,
            },
            LogicalRect {
                left: body.right,
                top: body.top,
                right: geometry.column.right,
                bottom: body.bottom,
            },
        ];
        for count in [1, 6, 12, 23, 24] {
            let harness = Harness::new(&page_of(count), true);
            for (_, rect) in harness.start.item_places() {
                for zone in zones {
                    let overlaps = rect.left < zone.right && zone.left < rect.right;
                    assert!(!overlaps, "{rect:?} reaches the zone {zone:?}");
                }
            }
        }
        // On the first page the left zone does nothing; the right one makes a
        // page past the last, which goes again when the tile drops elsewhere.
        let mut harness = Harness::new(&page_of(6), true);
        harness.lift_to(centre(0), point(8.0, 300.0));
        harness.rest(800);
        assert_eq!(harness.start.page, 0);
        harness.glide(point(8.0, 300.0), point(592.0, 300.0), 20);
        harness.rest(700);
        assert_eq!(
            harness.start.page, 1,
            "the right zone flipped to a new page"
        );
        harness.glide(point(592.0, 300.0), point(560.0, 700.0), 6);
        harness.release(point(560.0, 700.0));
        assert!(harness.edits.is_empty(), "off the grid cancels");
        assert_eq!(harness.start.page, 0, "the tile and the view go home");
        assert_eq!(
            harness.start.layout.pages.len(),
            1,
            "the drag's page vanished"
        );
    }

    #[test]
    fn every_cancel_sends_the_tile_home_and_never_unpins() {
        let outside = point(900.0, 300.0);
        for ending in 0..3 {
            let mut harness = Harness::new(&page_of(5), true);
            let before = harness.targets();
            harness.lift_to(centre(2), outside);
            match ending {
                0 => harness.release(outside),
                1 => {
                    let outcome = harness.start.on_key_at(
                        crate::ui::start::StartKeyEvent::Pressed {
                            key: crate::ui::start::StartKey::Escape,
                            modifiers: StartModifiers::default(),
                            repeat: false,
                        },
                        harness.now,
                    );
                    harness.apply(outcome);
                }
                _ => harness.pointer(StartPointerEvent::CaptureLost),
            }
            assert!(harness.start.arrange.drag.is_none(), "ending {ending}");
            assert!(
                harness.edits.is_empty(),
                "ending {ending}: {:?}",
                harness.edits
            );
            assert_eq!(harness.targets(), before);
            assert!(
                harness.start.arrange.flight.is_some(),
                "ending {ending}: it flies home"
            );
            harness.rest(200);
            assert!(harness.start.arrange.flight.is_none(), "the flight ends");
        }
    }

    #[test]
    fn a_drop_is_planned_at_once_and_a_merge_dwell_restarts_on_movement() {
        let mut harness = Harness::new(&page_of(8), true);
        harness.lift_to(centre(0), centre(5));
        // The outer left quarter of tile 3 plans a drop there at once.
        let quarter = point(centre(3).x - 36.0, centre(3).y);
        harness.glide(centre(5), quarter, 8);
        let planned = harness
            .start
            .arrange
            .drag
            .as_ref()
            .and_then(|drag| drag.plan.as_ref().map(|plan| plan.anchor));
        assert!(planned.is_some(), "the drop is planned");
        // A dwell over a middle restarts while the pointer wanders past 4 DIP.
        let middle = centre(6);
        harness.glide(quarter, middle, 8);
        for step in 0..20 {
            let wobble = if step % 2 == 0 { 6.0 } else { -6.0 };
            harness.move_to(point(middle.x + wobble, middle.y));
        }
        assert!(
            harness
                .start
                .arrange
                .drag
                .as_ref()
                .is_some_and(|drag| drag.merge.is_none())
        );
        harness.rest(520);
        let target = harness
            .start
            .arrange
            .drag
            .as_ref()
            .and_then(|drag| drag.merge);
        assert!(
            target.is_some(),
            "a still pointer arms the merge after 500 ms"
        );
        harness.release(point(middle.x + 6.0, middle.y));
        assert!(matches!(
            harness.edits.last(),
            Some(LayoutEdit::MakeFolder { .. })
        ));
        assert!(
            harness.start.arrange.folder.is_none(),
            "the new group is named on its tile, its panel closed"
        );
        assert!(harness.start.arrange.name.is_some());
    }

    #[test]
    fn a_merge_names_its_group_in_edit_mode_and_outside_it_typing_searches() {
        for editing in [true, false] {
            let mut harness = Harness::new(&page_of(4), editing);
            harness.lift_to(centre(0), centre(1));
            harness.rest(520);
            assert!(harness.start.arrange.drag.as_ref().is_some_and(|drag| drag.merge.is_some()), "{editing}: armed");
            harness.release(centre(1));
            assert!(matches!(harness.edits.last(), Some(LayoutEdit::MakeFolder { .. })), "{editing}");
            assert_eq!(harness.start.arrange.name.is_some(), editing, "the name field only in edit mode");
            assert!(harness.start.focus.is_some(), "{editing}: the new group holds the focus");
            harness.start.on_key(crate::ui::start::StartKeyEvent::Character('a'));
            assert_eq!(harness.start.query.text().is_empty(), editing, "{editing}: typing searches outside edit mode");
        }
    }

    #[test]
    fn a_folder_springs_open_at_seven_hundred_milliseconds() {
        let mut text = page_of(3);
        text.push_str(
            "[folder.f]\nparent = page.p1\norder = 4\nsize = medium\n\
             [tile.in1]\nparent = folder.f\norder = 1\nsize = medium\ntarget = app:In1!App\n\
             [tile.in2]\nparent = folder.f\norder = 2\nsize = medium\ntarget = app:In2!App\n",
        );
        let mut harness = Harness::new(&text, true);
        harness.lift_to(centre(0), centre(3));
        harness.rest(520);
        assert!(harness.start.arrange.folder.is_none());
        harness.rest(240);
        assert_eq!(
            harness.start.arrange.folder.map(|folder| folder.index),
            Some(3)
        );
        let slot = harness.start.folder_item_rect(1).expect("the panel shows");
        let at = point(slot.left + 70.0, slot.top + 40.0);
        harness.glide(centre(3), at, 6);
        harness.release(at);
        assert!(matches!(
            harness.edits.last(),
            Some(LayoutEdit::MoveIntoFolder { index: Some(2), .. })
        ));
    }

    #[test]
    fn no_sequence_of_drags_loses_or_duplicates_a_tile() {
        let mut seed = 0x2545_F491_u32;
        let mut next = |bound: u32| {
            seed ^= seed << 13;
            seed ^= seed >> 17;
            seed ^= seed << 5;
            seed % bound.max(1)
        };
        for round in 0..12_u32 {
            let mut harness = Harness::new(&page_of(14), round % 2 == 0);
            harness.ids = Counter(u64::from(round) * 1000);
            let before = harness.targets();
            for _ in 0..10 {
                harness.settle_transients();
                let count = harness.start.current_items().len();
                if count == 0 {
                    break;
                }
                let places = harness.start.item_places();
                let Some((_, from)) = places.get(next(places.len() as u32) as usize).copied()
                else {
                    continue;
                };
                let start_at = point(from.left + 20.0, from.top + 20.0);
                let end = match next(5) {
                    0 => point(900.0, 300.0),
                    1 => point(300.0, 600.0),
                    _ => point(40.0 + next(520) as f32, 150.0 + next(360) as f32),
                };
                harness.lift_to(start_at, end);
                harness.rest(next(900) as u64);
                match next(6) {
                    0 => harness.pointer(StartPointerEvent::CaptureLost),
                    _ => harness.release(end),
                }
                harness.rest(200);
                assert!(harness.start.arrange.drag.is_none());
            }
            assert!(
                harness
                    .edits
                    .iter()
                    .all(|edit| !matches!(edit, LayoutEdit::Remove { .. }))
            );
            assert_eq!(
                harness.targets(),
                before,
                "round {round}: {:?}",
                harness.edits
            );
        }
    }

    #[test]
    fn hits_on_the_grid_name_the_tile_drawn_there() {
        let harness = Harness::new(&page_of(3), false);
        let hit = harness.start.hit_test(centre(2));
        assert_eq!(hit, Some(Target::Tile(2)));
    }
}
