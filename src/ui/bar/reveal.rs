//! The startup reveal's line: once, when Hexway starts with the reveal
//! asked for, a device pixel of the accent along a horizontal band's inner
//! edge grows from the Start end to the far end, then fades out, all on the
//! compositor. It rests invisible after, so nothing moves at rest; the bar
//! itself fades in on its own surface. A vertical bar has no line.

// -- Std Imports --
use std::time::{Duration, Instant};

// -- Crate Imports --
use super::Bar;
use super::spec::Orientation;
use crate::config::DockEdge;
use crate::render::theme::Palette;
use crate::render::{DpiScale, Easing, LayerKey, LayerMotion, LayerSpec, LogicalRect, Timing};

const REVEAL_KEY: LayerKey = LayerKey(25);
const GROW: Timing = Timing::new(300, Easing::Decelerate);
const FADE: Timing = Timing::new(300, Easing::Accelerate);
/// The most a first frame, which sets the line off, comes after it is asked for.
const FIRST_FRAME: Duration = Duration::from_millis(400);

impl Bar {
    /// Play the reveal's line from the next frame, once.
    pub fn start_reveal(&mut self) {
        self.reveal = 1;
        self.reveal_from = Some(Instant::now());
    }

    /// How long the reveal's line may still run at `now`; `None` once it is
    /// over.
    pub(super) fn reveal_left(&self, now: Instant) -> Option<Duration> {
        let end = self.reveal_from? + FIRST_FRAME + GROW.duration + FADE.duration;
        Some(end.saturating_duration_since(now)).filter(|left| !left.is_zero())
    }

    /// The reveal's line, once asked for, on a horizontal bar.
    pub(super) fn reveal_scene(&self, palette: &Palette, scale: DpiScale) -> Option<LayerSpec> {
        if self.reveal == 0 || self.spec.orientation() != Orientation::Horizontal {
            return None;
        }
        let pixel = scale.device_pixel();
        let top = match self.spec.edge {
            DockEdge::Top => self.bar_size.height - pixel,
            _ => self.spec.overhang(),
        };
        let line = LogicalRect {
            left: 0.0,
            top,
            right: self.bar_size.width,
            bottom: top + pixel,
        };
        let motion = LayerMotion::Sweep {
            grow: GROW,
            fade: FADE,
            generation: self.reveal,
        };
        Some(LayerSpec::solid(REVEAL_KEY, palette.accent, line, 0.0).with_opacity(0.0).with_motion(motion))
    }
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use crate::config::{BarForm, BarStyle, BarWidth, DockEdge};
    use crate::locale::Catalog;
    use crate::render::theme::Palette;
    use crate::render::{DpiScale, LayerMotion, LogicalSize};
    use crate::ui::bar::Bar;
    use crate::ui::bar::layout_tests::spec;

    #[test]
    fn the_line_plays_once_asked_along_the_inner_edge_of_a_horizontal_bar_only() {
        let palette = Palette::CORRIDOR;
        let scale = DpiScale::from_dots_per_inch(96);
        let mut bottom = Bar::new(spec(DockEdge::Bottom, BarForm::Docked, BarStyle::Premium, 48.0, BarWidth::Slim), Catalog::english());
        bottom.bar_size = LogicalSize { width: 1920.0, height: 48.0 };
        assert!(bottom.reveal_scene(&palette, scale).is_none(), "nothing before it is asked for");
        bottom.start_reveal();
        let line = bottom.reveal_scene(&palette, scale).expect("the line");
        assert_eq!((line.bounds.top, line.bounds.bottom, line.bounds.right), (0.0, 1.0, 1920.0), "the edge away from the screen's");
        assert_eq!(line.opacity, 0.0, "it rests invisible");
        assert!(matches!(line.motion, LayerMotion::Sweep { generation: 1, .. }));
        let mut top = Bar::new(spec(DockEdge::Top, BarForm::Islands, BarStyle::Console, 40.0, BarWidth::Slim), Catalog::english());
        top.bar_size = LogicalSize { width: 1280.0, height: 40.0 };
        top.start_reveal();
        let line = top.reveal_scene(&palette, scale).expect("the line");
        assert_eq!((line.bounds.top, line.bounds.bottom), (39.0, 40.0));
        let mut side = Bar::new(spec(DockEdge::Left, BarForm::Docked, BarStyle::Premium, 48.0, BarWidth::Slim), Catalog::english());
        side.start_reveal();
        assert!(side.reveal_scene(&palette, scale).is_none(), "a vertical bar has no line");
    }
}
