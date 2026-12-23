//! The window list holding still only for a drag: on a left-aligned and a
//! centred bar alike, a new window's button lands at once under a resting
//! pointer, with Start or a menu open, while only a dragged button holds the
//! list until it has flown home. Then the glide's parts: a kept button
//! slides, a new one fades in, a closed one fades out.

// -- Std Imports --
use std::time::Instant;

// -- Crate Imports --
use super::glide_parts::{PartContent, glide_parts};
use crate::config::{BarAlignment, BarForm, BarStyle, BarWidth, DockEdge, WindowButtons};
use crate::render::LayerMotion;
use crate::ui::bar::Bar;
use crate::ui::bar::layout_centred_tests::{lay_out_lineup, windows};
use crate::ui::bar::layout_tests::{bar_size, spec};
use crate::ui::bar::pointer::PointerEvent;
use crate::ui::bar::spec::BarSpec;
use crate::ui::bar::window_list::{FitMode, WindowListView};
use crate::ui::bar::window_list_bar::WindowButtonHit;
use crate::ui::bar::window_list_pointer_tests::{centre, slot, view};
use crate::ui::bar::window_list_tests::lay_out_with_list;

fn bar(alignment: BarAlignment) -> Bar {
    let spec = BarSpec { alignment, ..spec(DockEdge::Bottom, BarForm::Docked, BarStyle::Premium, 48.0, BarWidth::Slim) };
    let mut bar = Bar::new(spec, crate::locale::Catalog::english());
    bar.bar_size = bar_size(&spec, 1920.0, 1080.0);
    bar
}

fn list(keys: &[u64]) -> WindowListView {
    view(keys.iter().map(|key| slot(*key, "a")).collect(), WindowButtons::Icons)
}

fn shown(bar: &Bar) -> Vec<u64> {
    bar.window_list.shown().slots.iter().map(|slot| slot.key).collect()
}

#[test]
fn a_new_window_shows_at_once_under_a_resting_pointer_on_both_alignments() {
    for alignment in [BarAlignment::Left, BarAlignment::Centred] {
        let mut bar = bar(alignment);
        bar.layout = lay_out_with_list(&bar.spec, bar.bar_size, 2);
        bar.set_window_list(list(&[1, 2]));
        bar.on_mouse(PointerEvent::Moved { position: centre(&bar, 2) });
        assert_eq!(bar.hovered_window_button(), Some(WindowButtonHit::Slot(2)), "{alignment:?}");
        bar.set_start_open(true);
        assert!(bar.set_window_list(list(&[1, 2, 3])), "{alignment:?}");
        assert_eq!(shown(&bar), [1, 2, 3], "{alignment:?}: no wait for the pointer, Start or a settle");
        assert!(!bar.window_list.frozen(), "{alignment:?}");
        assert!(bar.set_window_list(list(&[1, 3])));
        assert_eq!(shown(&bar), [1, 3], "{alignment:?}: a closed window's button goes at once");
        assert!(!bar.window_list.is_placeholder(2));
    }
}

#[test]
fn only_a_dragged_button_holds_the_list_until_it_has_flown_home() {
    for alignment in [BarAlignment::Left, BarAlignment::Centred] {
        let mut bar = bar(alignment);
        bar.set_window_list(list(&[1]));
        bar.drag.lifted = true;
        bar.follow_list_hold();
        assert!(bar.window_list.frozen(), "{alignment:?}");
        bar.set_window_list(list(&[1, 2]));
        assert_eq!(shown(&bar), [1], "{alignment:?}: a lifted button holds it");
        bar.drag.returning = true;
        assert!(!bar.follow_list_hold(), "{alignment:?}: and so does its flight home");
        assert!(bar.end_flight());
        assert_eq!(shown(&bar), [1, 2], "{alignment:?}: the list lands once the flight is over");
    }
}

#[test]
fn a_glide_under_way_ends_when_the_look_or_the_size_changes() {
    let spec = BarSpec { alignment: BarAlignment::Centred, ..spec(DockEdge::Bottom, BarForm::Docked, BarStyle::Premium, 48.0, BarWidth::Slim) };
    let size = bar_size(&spec, 1920.0, 1080.0);
    let mut bar = Bar::new(spec, crate::locale::Catalog::english());
    bar.follow_glide_motion(crate::render::MotionScale::Full);
    let three = lay_out_lineup(&spec, 1920.0, &windows(3, FitMode::Icons, 0), false);
    let four = lay_out_lineup(&spec, 1920.0, &windows(4, FitMode::Icons, 0), false);
    let now = Instant::now();
    bar.begin_glide(&three, size, now);
    bar.begin_glide(&four, size, now);
    assert!(bar.glide_base(&four).is_some(), "the group glides");
    let wider = bar_size(&spec, 2560.0, 1440.0);
    let at_2560 = lay_out_lineup(&spec, 2560.0, &windows(4, FitMode::Icons, 0), false);
    bar.begin_glide(&at_2560, wider, now);
    assert!(bar.glide_base(&at_2560).is_none(), "a new size lands at once");
    bar.begin_glide(&three, size, now);
    bar.begin_glide(&four, size, now);
    assert!(bar.glide_base(&four).is_some(), "it glides again at the old size");
    bar.spec = BarSpec { aesthetic: BarStyle::Console, ..spec };
    bar.begin_glide(&four, size, now);
    assert!(bar.glide_base(&four).is_none(), "a new look lands at once");
    // Reduced motion is fades only, and Off is none: the group lands at once.
    for motion in [crate::render::MotionScale::Reduced, crate::render::MotionScale::Off] {
        let mut still = Bar::new(spec, crate::locale::Catalog::english());
        still.follow_glide_motion(motion);
        still.begin_glide(&three, size, now);
        still.begin_glide(&four, size, now);
        assert!(still.glide_base(&four).is_none() && still.glide_left(now).is_none(), "{motion:?}: no glide");
    }
}

#[test]
fn a_glide_slides_the_group_fades_a_new_button_in_and_a_closed_one_out() {
    let spec = BarSpec { alignment: BarAlignment::Centred, ..spec(DockEdge::Bottom, BarForm::Islands, BarStyle::Premium, 48.0, BarWidth::Slim) };
    let size = bar_size(&spec, 1920.0, 1080.0);
    let three = lay_out_lineup(&spec, 1920.0, &windows(3, FitMode::Icons, 0), false);
    let four = lay_out_lineup(&spec, 1920.0, &windows(4, FitMode::Icons, 0), false);
    assert_eq!(glide_parts(&three, &three, size), None, "nothing moved");
    let opens = glide_parts(&three, &four, size).expect("the group moves");
    let element = |part: &&super::glide_parts::GlidePart, key| matches!(part.content, PartContent::Element(element) if element.path.item == key && element.kind == crate::ui::bar::ModuleKind::WindowList);
    let new = opens.iter().find(|part| element(part, 4)).expect("the new button");
    assert!(matches!(new.motion, LayerMotion::From { opacity, offset, .. } if opacity == 0.0 && offset.x == 0.0), "fades in where it lands");
    let kept = opens.iter().find(|part| element(part, 1)).expect("a kept button");
    assert!(matches!(kept.motion, LayerMotion::From { offset, .. } if offset.x > 0.0), "slides left from where it stood");
    let halves = opens.iter().filter(|part| matches!(part.content, PartContent::Container(_))).count();
    assert_eq!(halves, 3, "the Start island whole, the windows' island as two halves");
    let closes = glide_parts(&four, &three, size).expect("the group moves back");
    let gone = closes.iter().find(|part| matches!(part.content, PartContent::Leaving(element, _) if element.path.item == 4)).expect("the closed button");
    assert_eq!(gone.opacity, 0.0, "it fades out where it stood");
}

#[test]
fn no_frame_of_any_glide_reaches_past_the_group_s_run() {
    use crate::ui::bar::layout_tests::{FORMS, STYLES, THICKNESSES};
    for form in FORMS {
        for style in STYLES {
            for thickness in THICKNESSES {
                for (length, media) in [(1920.0, false), (1920.0, true), (1366.0, false), (1366.0, true)] {
                    let spec = BarSpec { alignment: BarAlignment::Centred, ..spec(DockEdge::Bottom, form, style, thickness, BarWidth::Slim) };
                    let size = bar_size(&spec, length, 1080.0);
                    let lay = |keys: Vec<u64>| {
                        let input = crate::ui::bar::window_list::WindowListInput { children: vec![Vec::new(); keys.len()], keys, mode: Some(FitMode::Icons), hives: 0, dock: Vec::new() };
                        lay_out_lineup(&spec, length, &input, media)
                    };
                    for count in 0..=24_u64 {
                        let (small, big) = ((1..=count).collect::<Vec<_>>(), (1..=count + 1).collect::<Vec<_>>());
                        let middle: Vec<u64> = big.iter().copied().filter(|key| *key != count / 2 + 1).collect();
                        for (from, to) in [(lay(small.clone()), lay(big.clone())), (lay(big.clone()), lay(small)), (lay(big), lay(middle))] {
                            let run = to.group.expect("a group").run;
                            for part in glide_parts(&from, &to, size).unwrap_or_default() {
                                let LayerMotion::From { offset, .. } = part.motion else { continue };
                                let core = match part.content {
                                    PartContent::Element(element) | PartContent::Leaving(element, _) => element.visual,
                                    PartContent::Container(container) => crate::render::LogicalRect {
                                        left: part.bounds.left.max(container.bounds.left),
                                        right: part.bounds.right.min(container.bounds.right),
                                        ..container.bounds
                                    },
                                    PartContent::Separator(line) => crate::render::LogicalRect { left: line.center.x, right: line.center.x, ..part.bounds },
                                };
                                let label = format!("{form:?} {style:?} {thickness} {length} {media} n{count}");
                                // A docked Console group that fills its run to the end overhangs it by
                                // the 4 DIP gap its length leaves out.
                                let overhang = if (form, style, length) == (BarForm::Docked, BarStyle::Console, 1366.0) { 4.0 } else { 0.0 };
                                assert!(core.left + offset.x >= run.start - 1e-3, "{label}: {core:?} from {}", offset.x);
                                assert!(core.right + offset.x <= run.end + overhang + 1e-3, "{label}: {core:?} from {}", offset.x);
                            }
                        }
                    }
                }
            }
        }
    }
}
