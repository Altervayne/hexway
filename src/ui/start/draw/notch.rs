//! The notch: the account's avatar set into Start's top edge, half over it.
//! The bite is cut out of everything the frame drew, so the screen shows
//! through a gap ring around the avatar; the bite's rim is outlined on the
//! frame's side in the frame's own ink, then the avatar draws over the edge
//! and answers the pointer as the account does.

// -- Crate Imports --
use super::panel_shape::bite_shape;
use crate::config::BarStyle;
use crate::render::theme::Palette;
use crate::render::{Error as RenderError, LogicalRect, RenderContext};
use crate::ui::start::{Start, Target};

impl Start {
    /// The bite, its rim and the avatar over it, after the frame's edge.
    /// Nothing without a notch.
    pub(super) fn draw_notch(&mut self, context: &mut RenderContext<'_>, palette: &Palette) -> Result<(), RenderError> {
        let head = self.account_head();
        let Some(bite) = head.bite else {
            return Ok(());
        };
        context.cut_out(&bite_shape(self.style, bite, 0.0))?;
        // The rim sits a device pixel out, so its line lies on the frame.
        let pixel = context.dpi_scale().device_pixel();
        let rim = LogicalRect {
            left: bite.left - pixel,
            top: bite.top - pixel,
            right: bite.right + pixel,
            bottom: bite.bottom + pixel,
        };
        let ink = match self.style {
            BarStyle::Premium => palette.stroke_subtle,
            BarStyle::Console => palette.stroke_strong,
        };
        let frame = self.geometry().frame;
        context.with_clip(LogicalRect { top: frame.top, ..rim }, |context| {
            context.outline_shape(&bite_shape(self.style, bite, pixel), ink)
        })?;
        // Half of it stands over the screen itself.
        let solid = *self.solid_palette(palette);
        self.draw_head_avatar(context, &solid, &head)?;
        if !self.editing_account_name() {
            self.hits.push((head.avatar, Target::Account));
        }
        Ok(())
    }
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::bite_shape;
    use crate::config::{AccountLayout, BarStyle, NotchSize};
    use crate::render::{LayerPainter, LogicalPoint, LogicalRect, RenderDevice, Shape, ShapeAxis};
    use crate::render::theme::Palette;
    use crate::ui::start::drag::drag_harness::Harness;
    use crate::ui::start::{Start, StartButton, StartModifiers, StartPainter, StartPointerEvent};

    /// Start's base frame drawn on a real device: the alpha of each pixel,
    /// row by row, 860 across.
    fn drawn(start: &mut Start) -> Vec<u8> {
        let device = RenderDevice::new().expect("a render device");
        let palette = Palette::CORRIDOR;
        let mut painter = StartPainter { start, palette: &palette };
        let pixels = device.draw_pixels(860, 96, |context| painter.paint_base(context)).expect("drawn");
        pixels.bytes().chunks_exact(4).map(|pixel| pixel[3]).collect()
    }

    fn notched(style: BarStyle) -> Start {
        let mut start = Harness::new("", false).start;
        start.account.layout = AccountLayout::Notch;
        start.style = style;
        start
    }

    #[test]
    fn the_bite_shows_the_screen_through_a_ring_around_the_avatar() {
        for style in [BarStyle::Premium, BarStyle::Console] {
            let mut start = notched(style);
            let middle = start.geometry().side.left + 128.0;
            let alphas = drawn(&mut start);
            let alpha = |x: f32, y: usize| alphas[y * 860 + x as usize];
            assert_eq!(alpha(middle, 29), 0, "{style:?}: the gap ring under the avatar");
            assert_eq!(alpha(middle - 30.0, 2), 0, "{style:?}: the ring beside it");
            assert!(alpha(middle, 10) > 0, "{style:?}: the avatar over the bite");
            assert!(alpha(middle - 60.0, 10) > 0, "{style:?}: the frame beside the bite");
            assert!(alpha(middle, 40) > 0, "{style:?}: the frame under it");
        }
    }

    #[test]
    fn a_large_notch_rings_its_larger_avatar_in_a_larger_bite() {
        for style in [BarStyle::Premium, BarStyle::Console] {
            let mut start = notched(style);
            start.account.notch_size = NotchSize::Large;
            let middle = start.geometry().side.left + 128.0;
            let alphas = drawn(&mut start);
            let alpha = |x: f32, y: usize| alphas[y * 860 + x as usize];
            assert_eq!(alpha(middle, 37), 0, "{style:?}: the gap ring under the avatar");
            assert_eq!(alpha(middle - 38.0, 2), 0, "{style:?}: the ring beside it");
            assert!(alpha(middle, 10) > 0, "{style:?}: the avatar over the bite");
            assert!(alpha(middle, 45) > 0, "{style:?}: the frame under it");
        }
    }

    #[test]
    fn the_console_bite_scales_with_the_avatar_and_the_medium_one_is_unchanged() {
        let square = |radius: f32| LogicalRect { left: 128.0 - radius, top: -radius, right: 128.0 + radius, bottom: radius };
        let hexagon = |bounds, point_depth| Shape::Hexagon { bounds, point_depth, axis: ShapeAxis::Horizontal };
        let medium = LogicalRect { left: 96.0, top: -30.0, right: 160.0, bottom: 30.0 };
        assert_eq!(bite_shape(BarStyle::Console, square(32.0), 0.0), hexagon(medium, 16.0));
        let rim = LogicalRect { left: 95.0, top: -31.0, right: 161.0, bottom: 31.0 };
        assert_eq!(bite_shape(BarStyle::Console, square(32.0), 1.0), hexagon(rim, 16.0), "the rim a pixel out");
        let Shape::Hexagon { bounds, point_depth, .. } = bite_shape(BarStyle::Console, square(40.0), 0.0) else {
            panic!("a hexagon");
        };
        let scale = 72.0 / 56.0;
        assert!((bounds.width() - 64.0 * scale).abs() < 1e-4, "{bounds:?}");
        assert!((bounds.height() - 60.0 * scale).abs() < 1e-4, "{bounds:?}");
        assert!((point_depth - 16.0 * scale).abs() < 1e-4);
        assert_eq!(bite_shape(BarStyle::Premium, square(40.0), 0.0), Shape::RoundedRect { bounds: square(40.0), radius: 40.0 });
    }

    #[test]
    fn the_avatar_over_the_edge_opens_the_account_menu() {
        let mut start = notched(BarStyle::Premium);
        drawn(&mut start);
        let avatar = LogicalPoint { x: start.geometry().side.left + 128.0, y: -14.0 };
        let (button, modifiers) = (StartButton::Primary, StartModifiers::default());
        start.on_pointer(StartPointerEvent::Pressed { position: avatar, button, modifiers, touch: false });
        start.on_pointer(StartPointerEvent::Released { position: avatar, button, modifiers });
        assert!(start.arrange.menu.as_ref().is_some_and(|menu| menu.is_account()), "the menu opens from the notch");
    }
}
