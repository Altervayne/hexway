//! A tooltip surface: one never-activated, click-through window that shows a
//! short card of words beside a rectangle, drawn as the hover card is, and
//! left out of screen captures only while a recording runs, so no tip lands
//! in the video. It stands 8 DIP off the rectangle, below it or above where the
//! screen has no room, centred on it and kept inside the screen; a tip asked
//! to stand beside it stands 4 DIP to its right, or to its left where the
//! screen has no room, centred on its height. The caller
//! owns the timing (a rest before it shows, a press or a leave that hides
//! it); the surface only places, draws and hides. Its surface moves to a
//! rebuilt render device with every other.

// -- Crate Imports --
use crate::config::BarStyle;
use crate::error::Error;
use crate::platform::{PhysicalSize, ScreenRectangle, Window, WindowHandle, create_tip_window, set_capture_exclusion};
use crate::render::theme::Palette;
use crate::render::{
    Color, DpiScale, Error as RenderError, LogicalPoint, MotionScale, Presence, RenderDevice, SurfaceOpacity, WindowSurface,
};
use crate::ui::motion::HOVER;
use crate::ui::copy::KeyPart;
use crate::ui::{CARD_MARGIN, CardContent, ChordTipPainter, with_chord_row};

/// How far the panel stands off the rectangle it belongs to, in DIPs, under
/// it and beside it.
const OFF_ANCHOR: f32 = 8.0;
const OFF_ANCHOR_BESIDE: f32 = 4.0;

/// Which side of its rectangle a tip stands on.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum TipStand {
    /// Under the rectangle, over it where the screen has no room below.
    Under,
    /// To the right of the rectangle, to its left where the screen has no
    /// room on the right.
    Beside,
}

/// Where a tip belongs: the rectangle it is about and the screen it shows
/// on, both in physical pixels of the desktop, and that screen's DPI. A tip
/// that must clear something hung under its control, such as a bar's hint
/// plate, takes an anchor reaching down to that thing's bottom edge.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct TipPlace {
    pub(crate) anchor: ScreenRectangle,
    pub(crate) screen: ScreenRectangle,
    pub(crate) dpi: u32,
    pub(crate) side: TipStand,
}

/// What a tip is drawn with.
#[derive(Clone, Copy)]
pub(crate) struct TipLook<'a> {
    pub(crate) style: BarStyle,
    pub(crate) palette: &'a Palette,
    pub(crate) motion: MotionScale,
    /// Whether a recording runs: the tip is then left out of captures.
    pub(crate) recording: bool,
}

/// The tip's window. Field order is drop order: the surface releases before
/// the window is destroyed.
pub(crate) struct TipSurface {
    handle: WindowHandle,
    surface: WindowSurface,
    shown: bool,
    /// Whether the window is left out of captures now.
    excluded: bool,
    window: Window,
}

impl TipSurface {
    /// The window and its surface, hidden until the first tip.
    pub(crate) fn new(device: &RenderDevice) -> Result<TipSurface, Error> {
        let placement = ScreenRectangle { left: 0, top: 0, right: 64, bottom: 44 };
        let window = create_tip_window(placement)?;
        let size = PhysicalSize { width: 64, height: 44 };
        let mut surface = device.create_window_surface(window.handle(), size, 96, SurfaceOpacity::Translucent)?;
        surface.set_presence(Presence::Hidden, MotionScale::Off)?;
        Ok(TipSurface { handle: window.handle(), surface, shown: false, excluded: false, window })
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
        self.follow_recording(look.recording);
        let layout = with_chord_row(content.layout(&width_of, 0.0), chord, &width_of);
        let scale = DpiScale::from_dots_per_inch(place.dpi);
        let physical = |value: f32| scale.logical_to_physical(value);
        let window_size = layout.window_size();
        let size = (physical(window_size.width), physical(window_size.height));
        let off = if place.side == TipStand::Beside { OFF_ANCHOR_BESIDE } else { OFF_ANCHOR };
        let (left, top) = tip_origin(place, size, (physical(off), physical(CARD_MARGIN)));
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

    /// Leave the window out of captures exactly while `recording`. A refusal
    /// is tried again at the next tip.
    fn follow_recording(&mut self, recording: bool) {
        if let Some(left_out) = exclusion_to_set(self.excluded, recording) {
            if set_capture_exclusion(&self.window, left_out) {
                self.excluded = left_out;
            } else if left_out {
                eprintln!("hexway: Windows could not leave a tip out of screen captures");
            }
        }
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

/// The exclusion to set on a tip left out of captures as `excluded` says: a
/// tip is left out exactly while a recording runs, so it changes only when
/// the two differ.
fn exclusion_to_set(excluded: bool, recording: bool) -> Option<bool> {
    (excluded != recording).then_some(recording)
}

/// The top-left of a tip window of `size` (physical pixels) for `place`,
/// given the gap off the anchor and the shadow margin round the panel: the
/// panel centred under the anchor, or over it where the screen has no room
/// below, and the panel with its margin kept inside the screen. A tip beside
/// its anchor stands to its right, or to its left where the screen has no
/// room, centred on the anchor's height.
pub(crate) fn tip_origin(place: TipPlace, size: (i32, i32), (gap, margin): (i32, i32)) -> (i32, i32) {
    let (panel_width, panel_height) = (size.0 - margin * 2, size.1 - margin * 2);
    let TipPlace { anchor, screen, side, .. } = place;
    let kept_across = |left: i32| left.min(screen.right - margin - panel_width).max(screen.left + margin);
    let kept_down = |top: i32| top.min(screen.bottom - margin - panel_height).max(screen.top + margin);
    let (left, top) = match side {
        TipStand::Under => {
            let below = anchor.bottom + gap;
            let above = anchor.top - gap - panel_height;
            let top = if below + panel_height + margin <= screen.bottom { below } else { above };
            (kept_across((anchor.left + anchor.right - panel_width) / 2), kept_down(top))
        }
        TipStand::Beside => {
            let right = anchor.right + gap;
            let left = if right + panel_width + margin <= screen.right { right } else { anchor.left - gap - panel_width };
            (kept_across(left), kept_down((anchor.top + anchor.bottom - panel_height) / 2))
        }
    };
    (left - margin, top - margin)
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::{TipPlace, TipStand, exclusion_to_set, tip_origin};
    use crate::platform::ScreenRectangle;

    const SCREEN: ScreenRectangle = ScreenRectangle { left: 0, top: 0, right: 1920, bottom: 1080 };

    #[test]
    fn a_tip_is_left_out_of_captures_exactly_while_a_recording_runs() {
        assert_eq!(exclusion_to_set(false, true), Some(true), "a recording starts");
        assert_eq!(exclusion_to_set(true, false), Some(false), "it ended");
        assert_eq!(exclusion_to_set(false, false), None, "no recording: stays in captures");
        assert_eq!(exclusion_to_set(true, true), None, "already left out");
    }

    fn place(left: i32, top: i32) -> TipPlace {
        let anchor = ScreenRectangle { left, top, right: left + 32, bottom: top + 32 };
        TipPlace { anchor, screen: SCREEN, dpi: 96, side: TipStand::Under }
    }

    fn beside(left: i32, top: i32) -> TipPlace {
        TipPlace { side: TipStand::Beside, ..place(left, top) }
    }

    #[test]
    fn a_tip_whose_anchor_reaches_down_to_a_plate_stands_under_the_plate_and_still_inside_the_screen() {
        // A control at 16 to 48 down, its plate's bottom at 98.
        let mut cleared = place(500, 16);
        cleared.anchor.bottom = 98;
        assert_eq!(origin(cleared).1 + 8, 98 + 8, "the panel starts 8 under the plate");
        assert_eq!(origin(cleared).0, origin(place(500, 16)).0, "still centred on the control");
        let mut low = place(500, 1000);
        low.anchor.bottom = 1076;
        assert_eq!(origin(low).1 + 8 + 44 + 8, 1000, "no room under the plate: over the control");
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
    fn a_tip_beside_its_anchor_stands_4_to_the_right_centred_on_its_height() {
        // The anchor is 32 square at 100, 200; the panel is 100 by 44.
        let (left, top) = origin(beside(100, 200));
        assert_eq!(left + 8, 132 + 8, "4 off the anchor's right edge with the gap of 8 given");
        assert_eq!(top + 8, 200 + 16 - 22, "the panel's middle is the anchor's");
    }

    #[test]
    fn a_tip_beside_an_anchor_at_the_right_edge_flips_to_its_left_and_one_at_a_corner_stays_inside() {
        let flipped = origin(beside(1880, 200));
        assert_eq!(flipped.0 + 8, 1880 - 8 - 100, "the panel ends 8 before the anchor");
        let corner = origin(beside(1888, 1060));
        assert_eq!(corner.1 + 8 + 44 + 8, 1080, "kept inside the screen's bottom");
        assert!(corner.0 + 116 <= 1920, "and its right edge");
        let top_left = origin(beside(0, 0));
        assert_eq!((top_left.0 + 8, top_left.1 + 8), (40, 8), "beside the anchor, its margin inside the top");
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
