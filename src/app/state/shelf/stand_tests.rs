//! Where the notch's window stands, and what only live windows run, read in
//! the source.

// -- Crate Imports --
use super::LentGround;
use super::frame::{ground_after, in_pixels};
use super::stand::notch_placement;
use crate::platform::ScreenRectangle;
use crate::render::theme::Palette;
use crate::render::{DpiScale, LogicalRect, LogicalSize};
use crate::ui::{NotchFrame, ShelfNotch};

/// The function that begins with `name` in `source`.
pub(super) fn body<'a>(source: &'a str, name: &str) -> &'a str {
    let from = &source[source.find(name).unwrap_or_else(|| panic!("{name}"))..];
    &from[..from.find("\n    }\n").expect("its end")]
}

pub(super) fn in_order(body: &str, calls: &[&str]) {
    let mut from = 0;
    for call in calls {
        let at = body[from..].find(call).unwrap_or_else(|| panic!("{call} after {from} in {body}"));
        from += at + call.len();
    }
}

#[test]
fn the_window_starts_at_the_bar_s_corner_as_wide_on_any_screen_and_scale() {
    for dpi in [96, 120, 144, 192] {
        let height = DpiScale::from_dots_per_inch(dpi).logical_to_physical(32.0);
        let band = ScreenRectangle { left: -1920, top: 40, right: 0, bottom: 40 + height };
        let placed = notch_placement(band, dpi, ShelfNotch::closed_window_height());
        assert_eq!((placed.left, placed.top, placed.right), (-1920, 40, 0), "{dpi}");
        assert!(placed.bottom > band.bottom, "{dpi}");
    }
}

#[test]
fn each_part_of_the_region_lands_on_the_pixels_it_names_with_no_gap() {
    let frame = NotchFrame { palette: &Palette::CORRIDOR, glass: None, tint: &[] };
    for dpi in [96, 120, 144, 168, 192] {
        let notch = ShelfNotch::new(false, LogicalSize { width: 1024.0, height: 32.0 });
        let parts = in_pixels(&notch.reach(DpiScale::from_dots_per_inch(dpi), &frame), dpi);
        assert!(parts.windows(2).all(|pair| pair[0].bottom == pair[1].top && pair[1].width() > 0), "{dpi}: {parts:?}");
    }
}

/// A bar that gave its ground up before the notch drew one would show nothing
/// under its text, and so would one that kept it lent after a failed frame.
#[test]
fn the_bar_s_ground_is_lent_after_the_notch_s_frame_and_comes_back_before_the_notch_goes() {
    let frame = include_str!("frame.rs");
    in_order(body(frame, "fn draw_notch_now("), &["instance.glass.draw(", "ground_after(drawn.is_ok()", "instance.handle.place_below(instance.bar.bits());", "instance.window.show();", "self.lend_ground(ground);"]);
    in_order(body(include_str!("stand.rs"), "fn drop_notch("), &["self.lend_ground(None);", "self.shelf.notch = None;"]);
    in_order(body(frame, "fn lend_ground("), &["self.bars[index].lend_ground(ground)", "self.draw_bar_now(index);"]);
}

#[test]
fn the_bar_s_ink_always_matches_the_ground_it_stands_on() {
    use LentGround::{Glass, Solid};
    for lent in [None, Some(Solid), Some(Glass)] {
        assert_eq!(ground_after(false, (true, false), lent), None, "a frame that failed: its own");
        assert_eq!(ground_after(true, (true, false), lent), Some(Glass));
        assert_eq!(ground_after(true, (false, false), lent), Some(Solid));
    }
    assert_eq!(ground_after(true, (false, true), None), None, "its own until the glass shows");
    assert_eq!(ground_after(true, (false, true), Some(Glass)), Some(Solid), "an opaque frame under it");
}

#[test]
fn the_notch_follows_its_bar_through_a_fullscreen_app_and_everything_that_lays_bars_out() {
    let follow = include_str!("../pop_out/follow.rs");
    in_order(body(follow, "fn follow_fullscreen_with("), &["check_bar_band(handle, cause);", "self.keep_notch_under_its_bar();"]);
    in_order(body(follow, "fn follow_pop_outs("), &["self.follow_notch();", "self.follow_fullscreen(BandCause::BarsLaidOut);"]);
    for source in [include_str!("../bar_resize.rs"), include_str!("../shell_restart.rs"), include_str!("../render_recovery.rs")] {
        in_order(source, &["self.draw_bar_now(index);", "self.follow_notch();"]);
    }
    in_order(include_str!("../start_lifecycle.rs"), &["self.follow_fullscreen_for_hexway(source_bar);", "self.fold_notch();"]);
}

#[test]
fn while_start_or_a_panel_is_open_the_notch_stays_at_rest_under_the_pointer() {
    let quiet = body(include_str!("stand.rs"), "fn notch_is_quiet(");
    for open in ["self.start.visible && !self.start.closing", "self.flyout.visible", "self.status_flyout.visible"] {
        assert!(quiet.contains(open), "{open}");
    }
    assert!(body(include_str!("pointer.rs"), "fn on_notch_mouse(").contains("MouseEvent::Moved { .. } => !quiet"));
    assert!(body(include_str!("../glass/panels.rs"), "fn after_panel_frame(").contains("self.quiet_notch();"), "one opened by a key");
}

#[test]
fn its_window_is_as_high_as_the_notch_needs_before_each_frame_and_low_once_closed() {
    in_order(body(include_str!("frame.rs"), "fn draw_notch_now("), &["instance.notch.step(Instant::now());", "instance.fit_window();", "instance.glass.draw(", "set_hit_region(&cut);"]);
    for dpi in [96, 144, 192, 288] {
        let band = ScreenRectangle { left: 0, top: 0, right: 3840, bottom: 96 };
        let closed = notch_placement(band, dpi, ShelfNotch::closed_window_height());
        assert!(closed.height() as f32 <= 226.0 * dpi as f32 / 96.0, "{dpi}: {closed:?}");
    }
}

#[test]
fn a_notch_of_the_same_size_in_other_pixels_is_cut_again() {
    let flat = [LogicalRect { left: 900.0, top: 28.0, right: 1020.0, bottom: 32.0 }];
    assert_ne!(in_pixels(&flat, 96), in_pixels(&flat, 192));
    in_order(body(include_str!("frame.rs"), "fn draw_notch_now("), &["let cut = in_pixels(&instance.reach, instance.dpi);", "if instance.cut != cut {", "set_hit_region(&cut);"]);
}

#[test]
fn its_window_is_made_never_to_be_activated_with_no_work_area_and_only_the_main_screen_s_bar_carries_it() {
    let roles = include_str!("../../../platform/window_roles.rs");
    let made = &roles[roles.find("fn create_notch_window(").expect("the window")..];
    let made = &made[..made.find("\n}\n").expect("its end")];
    assert!(made.contains("WindowRole::Flyout") && made.contains("WS_EX_NOACTIVATE") && made.contains("WS_EX_TOPMOST"));
    assert!(!include_str!("mod.rs").contains("reserve_appbar_space") && !include_str!("stand.rs").contains("SetFocus"));
    assert!(body(include_str!("stand.rs"), "fn notch_bar(").contains("reserved_middle"));
    assert!(include_str!("../bar_spec.rs").contains("reserved_middle: self.part == BarPart::TopBar && self.is_main"));
}

#[test]
fn a_notch_at_rest_has_no_timer_and_on_glass_none_for_its_frames() {
    let arm = body(include_str!("frame.rs"), "fn arm_notch_timer(");
    assert!(arm.contains("None => instance.handle.stop_timer(NOTCH_TIMER)") && arm.contains("instance.notch.wait(Instant::now(), composed)"));
    let covers = body(include_str!("../glass/bars.rs"), "fn cover_lost_bars(");
    assert!(covers.contains("bar.lent.is_none()"), "a bar on the notch's glass goes with it");
}
