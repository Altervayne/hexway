//! The bar's badges against a laid-out bar: a progress value repaints only
//! when its lane draws differently at the bar's scale, a lane of unknown
//! length ticks the bar only while it shows and moves, and Focus or Windows'
//! own switch hide overlays while progress stays. On a Wide bar only an app's
//! row and a hive member's row draw a lane; a hive's plate draws no badge.

// -- Crate Imports --
use super::Bar;
use super::layout::{Zone, lay_out};
use super::layout_tests::{bar_size, every_spec};
use super::spec::BarSpec;
use super::window_list::{LaneState, MemberRow, OverlayShown, ProgressShown, SlotBadge, WindowChild, WindowSlot};
use super::window_list_pointer_tests::{laid_out_bar, slot, view};
use crate::config::WindowButtons;
use crate::render::DpiScale;
use crate::ui::status::AttentionShown;

fn with_progress(key: u64, state: LaneState, value: Option<u16>) -> WindowSlot {
    WindowSlot { badge: SlotBadge { overlay: None, progress: Some(ProgressShown { state, value }), call: None }, ..slot(key, "a") }
}

fn bar_with(slot: WindowSlot) -> Bar {
    let mut bar = laid_out_bar(2);
    bar.badges.scale.set(Some(DpiScale::from_dots_per_inch(96)));
    bar.set_window_list(view(vec![slot, super::window_list_pointer_tests::slot(2, "b")], WindowButtons::Icons));
    bar
}

fn offer(bar: &mut Bar, slot: WindowSlot) -> bool {
    bar.set_window_list(view(vec![slot, super::window_list_pointer_tests::slot(2, "b")], WindowButtons::Icons))
}

#[test]
fn a_progress_value_repaints_only_when_its_lane_moves() {
    let mut bar = bar_with(with_progress(1, LaneState::Normal, Some(30_000)));
    assert!(!offer(&mut bar, with_progress(1, LaneState::Normal, Some(30_010))), "the same pixels");
    let shown = bar.window_list.slot(1).and_then(|slot| slot.badge.progress).and_then(|progress| progress.value);
    assert_eq!(shown, Some(30_010), "the value is kept all the same");
    assert!(offer(&mut bar, with_progress(1, LaneState::Normal, Some(60_000))), "the fill grew");
    assert!(offer(&mut bar, with_progress(1, LaneState::Paused, Some(60_000))), "another shape");
    assert!(offer(&mut bar, with_progress(1, LaneState::Error, Some(1))), "an error");
    assert!(!offer(&mut bar, with_progress(1, LaneState::Error, Some(50_000))), "an error ignores its value");
    assert!(offer(&mut bar, slot(1, "a")), "progress ending repaints");
}

#[test]
fn a_title_change_beside_an_alike_lane_repaints_only_where_titles_draw() {
    let mut bar = bar_with(with_progress(1, LaneState::Normal, Some(30_000)));
    let titles = bar.titles_drawn();
    let retitled = WindowSlot { label: "b".to_owned(), ..with_progress(1, LaneState::Normal, Some(30_010)) };
    assert_eq!(offer(&mut bar, retitled), titles);
}

#[test]
fn an_unknown_length_ticks_the_bar_only_while_it_moves() {
    let mut bar = bar_with(with_progress(1, LaneState::Unknown, None));
    bar.follow_motion(crate::render::MotionScale::Full);
    assert!(bar.badge_tick(1), "the segment steps");
    assert!(!bar.badge_tick(1), "the same second");
    assert!(bar.badge_tick(6), "6 is place 2");
    bar.set_attention(AttentionShown::Still);
    assert!(!bar.badge_tick(7), "Quiet mode keeps it still");
    bar.set_attention(AttentionShown::Full);
    bar.set_presenting(true);
    assert!(!bar.badge_tick(8), "presenting keeps it still");
    bar.set_presenting(false);
    bar.follow_motion(crate::render::MotionScale::Off);
    assert!(!bar.badge_tick(9), "motion off keeps it still");
    let plain = bar_with(with_progress(1, LaneState::Normal, Some(1)));
    plain.follow_motion(crate::render::MotionScale::Full);
    assert!(!plain.badge_tick(1) && !plain.badge_tick(2), "a fill never ticks");
}

#[test]
fn focus_and_windows_switch_hide_overlays_and_leave_progress() {
    let overlay = WindowSlot {
        badge: SlotBadge { overlay: Some(OverlayShown { epoch: 1, sequence: 4, previous: None }), progress: None, call: None },
        ..slot(1, "a")
    };
    let mut bar = bar_with(overlay);
    assert!(bar.badge_look().overlays);
    assert!(bar.set_overlays_hidden(true), "a shown overlay goes");
    assert!(!bar.badge_look().overlays);
    bar.set_overlays_hidden(false);
    bar.set_attention(AttentionShown::PipOnly);
    assert!(!bar.badge_look().overlays, "Focus");
    assert!(bar.badge_look().still, "Focus stills the lane but keeps it");
    bar.set_attention(AttentionShown::Still);
    assert!(bar.badge_look().overlays, "Quiet mode keeps overlays");
}

#[test]
fn the_clock_s_second_picks_one_of_four_places() {
    let bar = bar_with(with_progress(1, LaneState::Unknown, None));
    bar.follow_motion(crate::render::MotionScale::Full);
    for (second, place) in [(1, 1), (6, 2), (7, 3), (8, 0), (59, 3)] {
        bar.badge_tick(second);
        assert_eq!(bar.badge_look().step, place, "{second}");
    }
}

#[test]
fn presenting_or_the_switch_repaint_only_a_bar_whose_badges_they_change() {
    let mut bar = bar_with(with_progress(1, LaneState::Unknown, None));
    assert!(bar.set_presenting(true), "an unknown length stops");
    assert!(!bar.set_presenting(true), "no change");
    assert!(!bar.set_overlays_hidden(true), "no overlay shows");
    let mut filled = bar_with(with_progress(1, LaneState::Normal, Some(9)));
    assert!(!filled.set_presenting(true), "a fill never moves");
    let overlay = SlotBadge { overlay: Some(OverlayShown { epoch: 1, sequence: 4, previous: None }), progress: None, call: None };
    let mut dotted = bar_with(WindowSlot { badge: overlay, ..slot(1, "a") });
    assert!(dotted.set_overlays_hidden(true));
    assert!(!dotted.set_overlays_hidden(true), "no change");
    assert!(dotted.set_overlays_hidden(false), "shown again");
    let hive = WindowSlot { badge: overlay, hive: Some(hive_face()), ..slot(1, "a") };
    assert!(!bar_with(hive).set_overlays_hidden(true), "a hive carries no badge");
}

#[test]
fn a_bar_that_has_not_drawn_yet_repaints_for_any_new_value() {
    let mut bar = bar_with(with_progress(1, LaneState::Normal, Some(30_000)));
    bar.badges.scale.set(None);
    assert!(offer(&mut bar, with_progress(1, LaneState::Normal, Some(30_010))));
}

#[test]
fn a_value_on_a_button_not_laid_out_repaints_nothing() {
    let mut bar = laid_out_bar(2);
    bar.badges.scale.set(Some(DpiScale::from_dots_per_inch(96)));
    let three = |value: u16| view(vec![slot(1, "a"), slot(2, "b"), with_progress(3, LaneState::Normal, Some(value))], WindowButtons::Icons);
    bar.set_window_list(three(1_000));
    assert!(!bar.set_window_list(three(60_000)));
}

#[test]
fn on_a_wide_bar_member_and_window_rows_each_repaint_for_their_own_lane() {
    let member = Some(MemberRow { icon: None, initial: 'A', color: None });
    let mut bar = wide_bar_with(|value| [child(10, member.clone(), Some(value)), child(11, None, Some(value))]);
    let offer_rows = |bar: &mut Bar, member_value: u16, window_value: u16| {
        bar.set_window_list(wide_view([child(10, member.clone(), Some(member_value)), child(11, None, Some(window_value))]))
    };
    assert!(offer_rows(&mut bar, 30_000, 60_000), "a window row draws its own lane");
    assert!(!offer_rows(&mut bar, 30_000, 60_010), "the window row's same pixels");
    assert!(!offer_rows(&mut bar, 30_010, 60_010), "the member's same pixels");
    assert!(offer_rows(&mut bar, 60_000, 60_010), "the member's lane moved");
    bar.follow_motion(crate::render::MotionScale::Full);
    let unknown = |member: Option<MemberRow>| WindowChild {
        badge: SlotBadge { overlay: None, progress: Some(ProgressShown { state: LaneState::Unknown, value: None }), call: None },
        ..child(11, member, None)
    };
    bar.set_window_list(wide_view([child(10, None, None), unknown(None)]));
    assert!(bar.badge_tick(1), "a window row's unknown length ticks");
    bar.set_window_list(wide_view([child(10, None, None), unknown(member.clone())]));
    assert!(bar.badge_tick(2), "a member's does");
    bar.set_window_list(wide_view([child(10, None, None), child(11, None, None)]));
    assert!(!bar.badge_tick(3), "no lane, no tick");
}

fn hive_face() -> crate::ui::bar::HiveFace {
    crate::ui::bar::HiveFace { monogram: "H".to_owned(), glyph: None, color: None, segments: Vec::new(), count: None, changed: false }
}

fn child(key: u64, member: Option<MemberRow>, value: Option<u16>) -> WindowChild {
    let progress = value.map(|value| ProgressShown { state: LaneState::Normal, value: Some(value) });
    WindowChild { key, window: Some(key as isize), title: "Notes".to_owned(), active: false, member, badge: SlotBadge { overlay: None, progress, call: None }, hung: false }
}

fn wide_view(children: [WindowChild; 2]) -> crate::ui::bar::WindowListView {
    let mut app = slot(1, "Code");
    app.windows = 2;
    app.children = children.to_vec();
    view(vec![app, slot(2, "Mail")], WindowButtons::Icons)
}

/// A Wide bar laid out with an app whose two rows `rows` gives at 30000.
fn wide_bar_with(rows: impl Fn(u16) -> [WindowChild; 2]) -> Bar {
    let wide = every_spec().into_iter().find(BarSpec::is_wide).expect("a wide spec");
    let size = bar_size(&wide, 1920.0, 1080.0);
    let mut bar = Bar::new(wide, crate::locale::Catalog::english());
    bar.set_window_list(wide_view(rows(30_000)));
    bar.layout = lay_out(&wide, size, &bar.modules_for(Zone::Start), &bar.modules_for(Zone::End), &bar.window_list_input());
    bar.badges.scale.set(Some(DpiScale::from_dots_per_inch(96)));
    bar
}
