//! A tooltip surface: one never-activated, click-through window that shows a
//! short card of words beside a rectangle, drawn as the hover card is, and
//! left out of screen captures so a tip over a frozen screen never lands in a
//! grab. It stands 8 DIP off the rectangle, below it or above where the
//! screen has no room, centred on it and kept inside the screen. The caller
//! owns the timing (a rest before it shows, a press or a leave that hides
//! it); the surface only places, draws and hides. Its surface moves to a
//! rebuilt render device with every other.

// -- Crate Imports --
use crate::config::BarStyle;
use crate::error::Error;
use crate::platform::{PhysicalSize, ScreenRectangle, Window, WindowHandle, create_tip_window};
use crate::render::theme::Palette;
use crate::render::{
    Color, DpiScale, Error as RenderError, LogicalPoint, MotionScale, Presence, RenderDevice, SurfaceOpacity, WindowSurface,
};
use crate::ui::motion::HOVER;
use crate::ui::copy::KeyPart;
use crate::ui::{CARD_MARGIN, CardContent, ChordTipPainter, with_chord_row};

/// How far the panel stands off the rectangle it belongs to, in DIPs.
const OFF_ANCHOR: f32 = 8.0;

/// Where a tip belongs: the rectangle it is about and the screen it shows
/// on, both in physical pixels of the desktop, and that screen's DPI.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct TipPlace {
    pub(crate) anchor: ScreenRectangle,
    pub(crate) screen: ScreenRectangle,
    pub(crate) dpi: u32,
    /// Which side the tip prefers: above when something belonging to the
    /// anchor, a hint plate, sits below it. With no room on the side it
    /// prefers, it takes the other.
    pub(crate) side: TipSide,
}

/// The side of its anchor a tip prefers.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum TipSide {
    #[cfg_attr(not(test), expect(dead_code, reason = "every tip so far belongs to a bar with a plate under it"))]
    Below,
    Above,
}

/// What a tip is drawn with.
#[derive(Clone, Copy)]
pub(crate) struct TipLook<'a> {
    pub(crate) style: BarStyle,
    pub(crate) palette: &'a Palette,
    pub(crate) motion: MotionScale,
}

/// The tip's window. Field order is drop order: the surface releases before
/// the window is destroyed.
pub(crate) struct TipSurface {
    handle: WindowHandle,
    surface: WindowSurface,
    shown: bool,
    window: Window,
}

impl TipSurface {
    /// The window and its surface, hidden until the first tip.
    pub(crate) fn new(device: &RenderDevice) -> Result<TipSurface, Error> {
        let placement = ScreenRectangle { left: 0, top: 0, right: 64, bottom: 44 };
        let (window, excluded) = create_tip_window(placement)?;
        let size = PhysicalSize { width: 64, height: 44 };
        let mut surface = device.create_window_surface(window.handle(), size, 96, SurfaceOpacity::Translucent)?;
        surface.set_presence(Presence::Hidden, MotionScale::Off)?;
        if !excluded {
            eprintln!("hexway: Windows could not leave a tip out of screen captures");
        }
        Ok(TipSurface { handle: window.handle(), surface, shown: false, window })
    }

    /// Show `content` at `place`, fading in when it was hidden.
    pub(crate) fn show(
        &mut self,
        device: &RenderDevice,
        (content, chord): (&CardContent, &[KeyPart]),
        (place, look): (TipPlace, TipLook<'_>),
    ) -> Result<(), RenderError> {
        let measure = device.text_core().measure_context();
        let width_of = |text: &str, style| measure.measure_text(text, style).width;
        let layout = with_chord_row(content.layout(&width_of, 0.0), chord, &width_of);
        let scale = DpiScale::from_dots_per_inch(place.dpi);
        let physical = |value: f32| scale.logical_to_physical(value);
        let window_size = layout.window_size();
        let size = (physical(window_size.width), physical(window_size.height));
        let (left, top) = tip_origin(place, size, (physical(OFF_ANCHOR), physical(CARD_MARGIN)));
        self.handle.move_to(ScreenRectangle { left, top, right: left + size.0, bottom: top + size.1 });
        let presence = match self.shown {
            true => Presence::Rest(1.0),
            false => Presence::ShowFrom { offset: LogicalPoint { x: 0.0, y: 0.0 }, timing: HOVER.enter },
        };
        let pixels = PhysicalSize { width: size.0.max(1) as u32, height: size.1.max(1) as u32 };
        let mut painter = ChordTipPainter { layout: &layout, chord, style: look.style, palette: look.palette };
        self.surface.resize(pixels, place.dpi)?;
        self.surface.set_presence(presence, look.motion)?;
        self.surface.draw_with_layers(device, Color::TRANSPARENT, look.motion, &mut painter)?;
        if !self.shown {
            self.window.show();
        }
        self.shown = true;
        Ok(())
    }

    /// Hide the tip at once.
    pub(crate) fn hide(&mut self) {
        if std::mem::take(&mut self.shown) {
            self.window.hide();
        }
    }

    /// Move the surface onto `device`.
    pub(crate) fn rebind(&mut self, device: &RenderDevice) -> Result<(), RenderError> {
        self.surface.rebind(device)
    }
}

/// The top-left of a tip window of `size` (physical pixels) for `place`,
/// given the gap off the anchor and the shadow margin round the panel: the
/// panel centred under the anchor, or over it where the screen has no room
/// below (the other way round for a tip that prefers above), and the panel
/// with its margin kept inside the screen.
pub(crate) fn tip_origin(place: TipPlace, size: (i32, i32), (gap, margin): (i32, i32)) -> (i32, i32) {
    let (panel_width, panel_height) = (size.0 - margin * 2, size.1 - margin * 2);
    let TipPlace { anchor, screen, .. } = place;
    let centred = (anchor.left + anchor.right - panel_width) / 2;
    let left = centred.min(screen.right - margin - panel_width).max(screen.left + margin);
    let below = anchor.bottom + gap;
    let above = anchor.top - gap - panel_height;
    let room_below = below + panel_height + margin <= screen.bottom;
    let room_above = above - margin >= screen.top;
    let top = match (place.side, room_below, room_above) {
        (TipSide::Above, _, true) | (TipSide::Below, false, _) => above,
        _ => below,
    };
    let top = top.min(screen.bottom - margin - panel_height).max(screen.top + margin);
    (left - margin, top - margin)
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::{TipPlace, TipSide, tip_origin};
    use crate::platform::ScreenRectangle;

    const SCREEN: ScreenRectangle = ScreenRectangle { left: 0, top: 0, right: 1920, bottom: 1080 };

    fn place(left: i32, top: i32) -> TipPlace {
        let anchor = ScreenRectangle { left, top, right: left + 32, bottom: top + 32 };
        TipPlace { anchor, screen: SCREEN, dpi: 96, side: TipSide::Below }
    }

    #[test]
    fn a_tip_that_prefers_above_goes_over_its_anchor_when_there_is_room_and_under_it_when_not() {
        let mut roomy = place(500, 300);
        roomy.side = TipSide::Above;
        let (_, top) = origin(roomy);
        assert_eq!(top + 8 + 44 + 8, 300, "the panel ends 8 over the anchor");
        let mut cramped = place(500, 22);
        cramped.side = TipSide::Above;
        assert_eq!(origin(cramped).1, origin(place(500, 22)).1, "no room above: it stands under, as any tip does");
    }

    /// A 100 by 44 panel with an 8 pixel margin, 8 off the anchor.
    fn origin(place: TipPlace) -> (i32, i32) {
        tip_origin(place, (116, 60), (8, 8))
    }

    #[test]
    fn a_tip_stands_centred_under_its_anchor() {
        // Panel left = 500 + 16 - 50 = 466; its window starts 8 before.
        assert_eq!(origin(place(500, 100)), (458, 132));
    }

    #[test]
    fn a_tip_with_no_room_below_goes_above_and_one_at_an_edge_stays_inside() {
        let low = origin(place(500, 1040));
        assert_eq!(low.1 + 8, 1040 - 8 - 44, "the panel's bottom is 8 over the anchor");
        let left_edge = origin(place(0, 100));
        assert_eq!(left_edge.0, 0, "the panel keeps its margin inside the screen");
        let right_edge = origin(place(1900, 100));
        assert_eq!(right_edge.0 + 116, 1920, "the window ends at the screen's edge");
    }

    #[test]
    fn a_tip_never_leaves_a_screen_that_does_not_start_at_the_origin() {
        let second = ScreenRectangle { left: 1920, top: 0, right: 3840, bottom: 1080 };
        let mut at = place(1925, 10);
        at.screen = second;
        let (left, top) = origin(at);
        assert!(left >= 1920 && top >= 0, "{left} {top}");
    }
}
