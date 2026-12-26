//! The pictures as painted, each in its place: a picture is painted when it
//! first shows, and again when what it shows, its size or the device changed.
//! A place keeps one image, so a colour being dragged replaces its pictures
//! rather than filling the device's cache.

// -- Crate Imports --
use super::super::SettingsView;
use super::super::rows::RowId;
use super::Picture;
use crate::render::{Error as RenderError, LogicalPoint, LogicalRect, LogicalSize, RenderContext, Shape};

/// The images' keys: these letters, then the place's own number.
const KEY: u64 = 0x4850_4943_0000_0000;

/// A picture's place: its row, and which of the row's it is.
type Place = (RowId, usize);

#[derive(Debug)]
struct Kept {
    place: Place,
    picture: Picture,
    pixels: (u32, u32),
    /// A device pixel's size when it was painted.
    pixel: f32,
}

#[derive(Debug, Default)]
pub(in crate::ui::settings) struct KeptPictures {
    places: Vec<Kept>,
    /// How many pictures were painted.
    #[cfg(test)]
    pub(super) painted: usize,
}

impl KeptPictures {
    /// The key of the image `picture` is kept under in `place`, and whether
    /// the image there still shows it.
    fn key_of(&mut self, place: Place, picture: &Picture, (pixels, pixel): ((u32, u32), f32)) -> (u64, bool) {
        let kept = Kept { place, picture: picture.clone(), pixels, pixel };
        let Some(at) = self.places.iter().position(|kept| kept.place == place) else {
            self.places.push(kept);
            return (KEY + self.places.len() as u64 - 1, false);
        };
        let held = &mut self.places[at];
        let same = held.picture == kept.picture && held.pixels == pixels && held.pixel == pixel;
        if !same {
            *held = kept;
        }
        (KEY + at as u64, same)
    }

    /// The keys of every image kept.
    fn keys(&self) -> Vec<u64> {
        (0..self.places.len() as u64).map(|at| KEY + at).collect()
    }
}

impl SettingsView {
    /// The images the window's pictures were kept under, for the application
    /// to drop with the window.
    pub fn picture_keys(&self) -> Vec<u64> {
        self.pictures.keys()
    }

    /// Draw `picture` in `view`, its corners cut to `plate`, painting it only
    /// when it is not the one kept in `place`. Out of the viewport it draws
    /// nothing.
    pub(in crate::ui::settings) fn draw_kept(
        &mut self,
        context: &mut RenderContext<'_>,
        place: (RowId, usize),
        (view, plate): (LogicalRect, Shape),
        picture: &Picture,
    ) -> Result<(), RenderError> {
        let viewport = self.regions().viewport;
        if view.bottom <= viewport.top || view.top >= viewport.bottom {
            return Ok(());
        }
        let view = context.dpi_scale().snap_rect(view);
        if picture.passes() {
            return context.with_shape_clip(&plate, |context| picture.paint(context, view));
        }
        let size = LogicalSize { width: view.width(), height: view.height() };
        let (key, same) = self.pictures.key_of(place, picture, (context.picture_pixels(size), context.dpi_scale().device_pixel()));
        if !same || !context.holds_image(key) {
            #[cfg(test)]
            {
                self.pictures.painted += 1;
            }
            let whole = LogicalRect { left: 0.0, top: 0.0, right: size.width, bottom: size.height };
            context.keep_picture(key, size, |context| picture.paint(context, whole))?;
        }
        let shape = if picture.cuts_itself() { Shape::Rect(view) } else { plate };
        context.fill_shape_with_image(&shape, key, 1.0).map(|_| ())
    }

    /// The place a preset to be saved takes: a dashed box with a plus.
    pub(in crate::ui::settings) fn draw_save_place(&self, context: &mut RenderContext<'_>, view: LogicalRect, (edge, ink): (crate::render::Color, crate::render::Color)) -> Result<(), RenderError> {
        let pixel = context.dpi_scale().device_pixel();
        let view = context.dpi_scale().snap_rect(view);
        for (from, to) in dashes(view.width()) {
            for top in [view.top, view.bottom - pixel] {
                context.fill_rect(LogicalRect { left: view.left + from, top, right: view.left + to, bottom: top + pixel }, edge)?;
            }
        }
        for (from, to) in dashes(view.height()) {
            for left in [view.left, view.right - pixel] {
                context.fill_rect(LogicalRect { left, top: view.top + from, right: left + pixel, bottom: view.top + to }, edge)?;
            }
        }
        let center = LogicalPoint { x: (view.left + view.right) / 2.0, y: (view.top + view.bottom) / 2.0 };
        let arm = PLUS / 2.0;
        let (level, upright) = ((center.x - arm, center.x + arm), (center.y - arm, center.y + arm));
        context.draw_line(LogicalPoint { x: level.0, y: center.y }, LogicalPoint { x: level.1, y: center.y }, PLUS_LINE, ink)?;
        context.draw_line(LogicalPoint { x: center.x, y: upright.0 }, LogicalPoint { x: center.x, y: upright.1 }, PLUS_LINE, ink)
    }
}

/// The plus in the place to save in: its length and its line.
const PLUS: f32 = 15.0;
const PLUS_LINE: f32 = 1.5;
/// About the length of a dash, which the gaps share.
const DASH: f32 = 3.0;

/// Dashes along `length`, one at each end.
fn dashes(length: f32) -> impl Iterator<Item = (f32, f32)> {
    let count = ((length / DASH - 1.0) / 2.0).round().max(1.0);
    let dash = length / (count * 2.0 + 1.0);
    (0..=count as usize).map(move |index| {
        let from = index as f32 * dash * 2.0;
        (from, from + dash)
    })
}
