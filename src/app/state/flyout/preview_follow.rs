//! A preview over a dock whose icons grow under the pointer: it stands over its
//! icon as the last frame drew it, and slides along with it, its window moved
//! and nothing drawn again. Held as the picker it goes on so while the icon
//! returns to its size, and comes to rest with it. A menu stands on the button
//! at rest from the start, so its rows never move under the pointer.

// -- Crate Imports --
use super::super::AppState;
use super::super::bar_instance::BarInstance;
use super::super::bar_stand::BarStand;
use super::super::chip_place::{chip_placement, clear_of_chip};
use crate::config::{BarPart, DockEdge};
use crate::platform::ScreenRectangle;
use crate::render::{DpiScale, LogicalRect};
use crate::ui::{FlyoutKind, WindowButtonHit, WindowFlyout};

/// Whether a surface of `kind`, `held` or passing, follows its icon as drawn.
fn follows_drawn(kind: FlyoutKind, held: bool) -> bool {
    !held || matches!(kind, FlyoutKind::Picker | FlyoutKind::Overflow | FlyoutKind::Tip | FlyoutKind::HiveCard)
}

/// Where a surface of `size` over `button`, in the DIPs of a bar whose window
/// is at `bounds`, stands off `stand` on `edge`, clear of `chip`.
fn preview_place(
    (edge, stand, scale): (DockEdge, &BarStand, DpiScale),
    bounds: ScreenRectangle,
    button: LogicalRect,
    size: (i32, i32),
    chip: Option<ScreenRectangle>,
) -> ScreenRectangle {
    let center = (
        bounds.left + scale.logical_to_physical((button.left + button.right) / 2.0),
        bounds.top + scale.logical_to_physical((button.top + button.bottom) / 2.0),
    );
    let beside = chip_placement(edge, stand.bounds, center, stand.work_area, size);
    clear_of_chip(edge, beside, chip, stand.work_area)
}

impl AppState {
    /// Whether the open surface follows its icon as `bar` draws it: a preview
    /// over a dock, held or not.
    pub(super) fn follows_drawn_icon(&self, bar: &BarInstance) -> bool {
        let follows = |flyout: &WindowFlyout| follows_drawn(flyout.kind(), flyout.is_held());
        bar.spec.part == BarPart::Dock && self.flyout.flyout.as_ref().is_none_or(follows)
    }

    /// Where the button `hit` on `bar` is for the open surface, in the bar's
    /// DIPs.
    pub(super) fn button_under_flyout(&self, bar: &BarInstance, hit: WindowButtonHit) -> Option<LogicalRect> {
        if self.follows_drawn_icon(bar) { bar.bar.shown_button_rect(hit) } else { bar.bar.window_button_rect(hit) }
    }

    /// Move the preview over its icon as the bar drew it last.
    pub(super) fn slide_preview(&mut self) {
        let Some((window, hit)) = self.flyout.opened_for else {
            return;
        };
        let Some(bar) = self.bars.iter().find(|bar| bar.handle == window) else {
            return;
        };
        let Some(button) = self.button_under_flyout(bar, hit) else {
            return;
        };
        let on = (bar.spec.edge, &bar.stand_over(button), DpiScale::from_dots_per_inch(bar.dpi));
        let surface = self.flyout.handle.screen_bounds();
        let size = (surface.width(), surface.height());
        let placement = preview_place(on, bar.handle.screen_bounds(), button, size, self.runs.chip.bounds());
        self.flyout.placed_on = Some(button);
        if placement != surface {
            self.flyout.handle.move_keeping_order(placement);
        }
    }
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::{follows_drawn, preview_place};
    use crate::app::state::bar_stand::BarStand;
    use crate::config::DockEdge;
    use crate::platform::ScreenRectangle;
    use crate::render::DpiScale;
    use crate::ui::{Bar, FlyoutKind, Magnify, WindowButtonHit};
    use std::time::{Duration, Instant};

    #[test]
    fn a_held_picker_follows_its_icon_and_a_menu_stays_where_it_opened() {
        for kind in [FlyoutKind::Picker, FlyoutKind::Overflow, FlyoutKind::HiveCard] {
            assert!(follows_drawn(kind, false) && follows_drawn(kind, true), "{kind:?}");
        }
        for kind in [FlyoutKind::Menu, FlyoutKind::BarMenu, FlyoutKind::Naming, FlyoutKind::Capture] {
            assert!(!follows_drawn(kind, true), "{kind:?}");
        }
    }

    #[test]
    fn a_preview_held_while_its_icon_is_grown_goes_down_with_it_without_a_jump() {
        let hit = WindowButtonHit::Slot(7);
        let mut bar = Bar::dock_for_test(9, 1920.0);
        let rest = bar.window_button_rect(hit).expect("its button");
        assert_eq!(bar.shown_button_rect(hit), Some(rest), "the same at rest, however it is asked");
        bar.point_for_test(rest.left + 6.0);
        let bounds = ScreenRectangle { left: 0, top: 952, right: 1920, bottom: 1080 };
        let place = |bar: &Bar| {
            let button = bar.shown_button_rect(hit).expect("its button");
            let stand = BarStand {
                bounds: ScreenRectangle { top: bounds.top + button.top.round() as i32, ..bounds },
                work_area: ScreenRectangle { left: 0, top: 0, right: 1920, bottom: 992 },
            };
            preview_place((DockEdge::Bottom, &stand, DpiScale::from_dots_per_inch(96)), bounds, button, (300, 200), None)
        };
        let grown = place(&bar);
        bar.set_magnify(Magnify::Held);
        assert_eq!(place(&bar), grown, "held: it stays where it was");
        let start = Instant::now();
        let mut last = grown;
        let mut frames = 0;
        while bar.magnify_wait().is_some() {
            bar.frame_for_test(start + Duration::from_millis(10 * frames));
            let now = place(&bar);
            assert!((now.left - last.left).abs() <= 8 && (0..=8).contains(&(now.top - last.top)), "{last:?} to {now:?}");
            last = now;
            frames += 1;
            assert!(frames < 20, "it comes to an end");
        }
        assert!(last.top > grown.top && bar.shown_button_rect(hit) == Some(rest), "down with its icon, and at rest over the button");
    }
}
