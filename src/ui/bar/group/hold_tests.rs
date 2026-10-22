//! A centred bar's group holding still and settling, on an injected clock: a
//! change waits 250 ms after the list last changed, a second at most, a
//! splash that blinks open and shut moves nothing, a closed window's button
//! stays drawn but answers nothing, Start and a menu hold the group, and a
//! left-aligned bar lands every change at once. Then the glide's parts: a
//! kept button slides, a new one fades in, a closed one fades out.

// -- Std Imports --
use std::time::{Duration, Instant};

// -- Crate Imports --
use super::glide_parts::{PartContent, glide_parts};
use crate::config::{BarAlignment, BarForm, BarStyle, BarWidth, DockEdge, WindowButtons};
use crate::render::LayerMotion;
use crate::ui::bar::Bar;
use crate::ui::bar::layout_centred_tests::{lay_out_lineup, windows};
use crate::ui::bar::layout_tests::{bar_size, spec};
use crate::ui::bar::spec::BarSpec;
use crate::ui::bar::window_list::{FitMode, WindowListView};
use crate::ui::bar::window_list_pointer_tests::{slot, view};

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

/// A centred bar showing `keys`, its first view settled.
fn settled(keys: &[u64]) -> Bar {
    let mut bar = bar(BarAlignment::Centred);
    bar.set_window_list(list(keys));
    assert!(bar.land_settled(Instant::now() + Duration::from_secs(2)));
    assert_eq!(shown(&bar), keys);
    bar
}

#[test]
fn a_new_window_waits_until_the_list_holds_still_for_250_ms() {
    let mut bar = settled(&[1, 2]);
    bar.set_window_list(list(&[1, 2, 3]));
    let now = Instant::now();
    assert_eq!(shown(&bar), [1, 2], "it waits");
    let left = bar.settle_left(now).expect("a change waits");
    assert!(left <= Duration::from_millis(250) && left > Duration::from_millis(200), "{left:?}");
    assert!(!bar.land_settled(now + Duration::from_millis(100)));
    assert!(bar.land_settled(now + Duration::from_millis(300)));
    assert_eq!(shown(&bar), [1, 2, 3]);
    assert_eq!(bar.settle_left(now), None, "nothing waits");
}

#[test]
fn a_splash_that_closes_before_the_settle_moves_nothing() {
    let mut bar = settled(&[1, 2]);
    bar.set_window_list(list(&[1, 2, 3]));
    assert_eq!(shown(&bar), [1, 2], "the splash waits");
    bar.set_window_list(list(&[1, 2]));
    assert_eq!(shown(&bar), [1, 2]);
    assert_eq!(bar.settle_left(Instant::now()), None, "nothing left to land");
    assert!(!bar.window_list.frozen());
}

#[test]
fn a_flickering_window_cannot_hold_a_change_off_past_a_second() {
    let mut bar = settled(&[1]);
    let first = Instant::now();
    bar.set_window_list(list(&[1, 2]));
    for _ in 0..4 {
        bar.set_window_list(list(&[1, 2, 3]));
        bar.set_window_list(list(&[1, 2]));
    }
    let left = bar.settle_left(first).expect("still waiting");
    assert!(left <= Duration::from_secs(1), "{left:?}");
    assert!(bar.land_settled(first + Duration::from_millis(1001)), "the ceiling lands it");
    assert_eq!(shown(&bar), [1, 2]);
}

#[test]
fn a_view_with_the_same_buttons_leaves_the_settle_s_time_alone() {
    let mut bar = settled(&[1, 2]);
    let start = Instant::now();
    bar.set_window_list_at(list(&[1, 2, 3]), start);
    let mut retitled = list(&[1, 2, 3]);
    retitled.slots[2].label = "b".to_owned();
    bar.set_window_list_at(retitled, start + Duration::from_millis(150));
    assert!(!bar.land_settled(start + Duration::from_millis(249)));
    assert!(bar.land_settled(start + Duration::from_millis(250)), "a new title is no new button");
    assert_eq!(shown(&bar), [1, 2, 3]);
}

#[test]
fn the_ceiling_lands_a_change_a_second_after_it_first_waited() {
    let mut bar = settled(&[1, 2]);
    let start = Instant::now();
    for step in 0..=9_u64 {
        let keys: &[u64] = if step % 2 == 0 { &[1, 2, 3] } else { &[1, 2, 4] };
        bar.set_window_list_at(list(keys), start + Duration::from_millis(200 * step));
    }
    assert!(!bar.land_settled(start + Duration::from_millis(999)));
    assert!(bar.land_settled(start + Duration::from_millis(1001)));
    assert_eq!(shown(&bar), [1, 2, 4]);
}

#[test]
fn a_file_dragged_over_the_bar_and_a_dragged_button_hold_a_due_change() {
    let past = Instant::now().checked_sub(Duration::from_secs(2)).expect("a past instant");
    let mut bar = settled(&[1]);
    bar.set_file_over(true);
    bar.set_window_list_at(list(&[1, 2]), past);
    assert!(!bar.land_settled(Instant::now()), "the file holds it");
    assert!(bar.set_file_over(false));
    assert_eq!(shown(&bar), [1, 2], "let go, a due change lands at once");
    bar.drag.lifted = true;
    bar.set_window_list_at(list(&[1]), past);
    assert!(!bar.land_settled(Instant::now()), "a lifted button holds it");
    bar.drag.returning = true;
    assert!(!bar.land_settled(Instant::now()), "and so does its flight home");
    assert!(bar.end_flight());
    assert_eq!(shown(&bar), [1], "home moves once the flight is over");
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
}

#[test]
fn a_closed_window_s_button_stays_drawn_and_inert_until_the_pointer_comes() {
    let mut bar = settled(&[1, 2, 3]);
    bar.set_window_list(list(&[1, 3]));
    assert!(bar.window_list.is_placeholder(2), "it answers nothing");
    assert!(bar.draws_gone_buttons(), "it still draws as it was");
    bar.set_pointer_over(true);
    assert!(!bar.draws_gone_buttons(), "under the pointer its place is empty");
}

#[test]
fn start_and_a_menu_hold_the_group_and_letting_go_lands_a_change_that_is_due() {
    let mut bar = settled(&[1]);
    let now = Instant::now();
    bar.set_start_open(true);
    bar.set_window_list(list(&[1, 2]));
    assert_eq!(bar.settle_left(now), None, "held: no timer");
    assert!(!bar.land_settled(now + Duration::from_secs(2)), "Start holds it");
    bar.set_start_open(false);
    assert!(bar.land_settled(now + Duration::from_secs(2)));
    assert_eq!(shown(&bar), [1, 2]);
    assert!(!bar.hold_group(true), "nothing waits, so nothing to draw");
    bar.set_window_list(list(&[1]));
    assert!(!bar.land_settled(now + Duration::from_secs(3)), "a menu holds it");
    assert!(bar.hold_group(false), "let go, the bar draws again to time the change");
    assert_eq!(shown(&bar), [1, 2], "not due yet");
    assert!(bar.land_settled(now + Duration::from_secs(3)));
    assert_eq!(shown(&bar), [1]);
}

#[test]
fn a_left_aligned_bar_lands_at_once_and_ignores_start_and_menus() {
    let mut bar = bar(BarAlignment::Left);
    bar.set_start_open(true);
    bar.hold_group(true);
    bar.set_window_list(list(&[1, 2]));
    assert_eq!(shown(&bar), [1, 2]);
    assert_eq!(bar.settle_left(Instant::now()), None);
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
                        let input = crate::ui::bar::window_list::WindowListInput { children: vec![Vec::new(); keys.len()], keys, mode: Some(FitMode::Icons), hives: 0 };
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
                                assert!(core.left + offset.x >= run.start - 1e-3, "{label}: {core:?} from {}", offset.x);
                                assert!(core.right + offset.x <= run.end + 1e-3, "{label}: {core:?} from {}", offset.x);
                            }
                        }
                    }
                }
            }
        }
    }
}
