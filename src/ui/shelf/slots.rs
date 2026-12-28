//! What the open card shows of the shelf, as the application gives it, and the
//! slots: one per file, with its picture, its name and what is known of it.

// -- Crate Imports --
use super::card_ink::CardInk;
use super::file_name::name_lines;
use crate::render::{DpiScale, Error as RenderError, GlyphFinish, LogicalRect, MeasureContext, RenderContext, TextAlignment, TextStyle};
use crate::ui::glyphs::glyph_edit::{CLOSE, FOLDER};
use crate::ui::glyphs::glyph_set::PAGE;
use crate::ui::start::icon_key;
use crate::ui::{FileVersion, IconOf, IconRequest};

pub(super) const SLOT: (f32, f32) = (172.0, 178.0);
/// Where a slot's parts stand in it: the room for its picture, which one in
/// any proportions stands in the middle of, as an icon does at its own size,
/// then its words, on the same lines in every slot.
const FACE_TOP: f32 = 6.0;
const FACE: (f32, f32) = (160.0, 112.0);
const ICON: f32 = 64.0;
const NAME_TOP: f32 = 122.0;
const LINE: f32 = 16.0;
const TEXT_SIDES: f32 = 6.0;
const DETAIL_SIDES: f32 = 1.0;
/// The bytes of a slot's images, for each device pixel a logical one has.
pub(super) const SLOT_BYTES: f32 = (FACE.0 * FACE.1 + ICON * ICON) * 4.0;
const REMOVE: (f32, f32) = (5.0, 22.0);
const REMOVE_GLYPH: f32 = 12.0;
pub(super) const SLOT_ROUND: f32 = 10.0;
const REMOVE_ROUND: f32 = 6.0;
const THUMBNAIL_ROUND: f32 = 4.0;
/// How strong the picture of a file that is gone is drawn.
const GONE: f32 = 0.45;
/// And how strong all of a slot is while its file is dragged away.
const AWAY: f32 = 0.4;
const NAME: TextStyle = TextStyle::CaptionStrong;
const DETAIL: TextStyle = TextStyle::Caption;

/// A file on the shelf as its slot shows it.
#[derive(Clone, Debug, PartialEq)]
pub struct ShelfSlot {
    /// Its name, with nothing in it that turns text around.
    pub name: String,
    /// What the line under it says, the longest that fits of these.
    pub detail: Vec<String>,
    /// It is not where the link points: dimmed, and it does not open.
    pub gone: bool,
    /// It is being dragged off the shelf: faint until that ends.
    pub away: bool,
    pub folder: bool,
    /// Its icon, once something answers there.
    pub icon: Option<IconOf>,
    /// The thumbnail to ask for, for a file; it takes the icon's place once
    /// it is here.
    pub thumbnail: Option<FileVersion>,
}

/// A slot laid out: its words measured once.
#[derive(Clone, Debug, PartialEq)]
pub(super) struct Slot {
    pub(super) shown: ShelfSlot,
    lines: (String, Option<String>),
    detail: String,
}

impl Slot {
    pub(super) fn of(shown: ShelfSlot, measure: &MeasureContext<'_>) -> Slot {
        let wide = |text: &str, style| measure.measure_text(text, style).width;
        let lines = name_lines(&shown.name, SLOT.0 - 2.0 * TEXT_SIDES, &|text| wide(text, NAME));
        let room = SLOT.0 - 2.0 * DETAIL_SIDES;
        let detail = shown.detail.iter().find(|text| wide(text, DETAIL) <= room).or(shown.detail.last()).cloned().unwrap_or_default();
        Slot { shown, lines, detail }
    }

    /// What to ask of the workers for its icon.
    pub(super) fn icon_request(&self, scale: DpiScale) -> Option<IconRequest> {
        Some(request(self.shown.icon.clone()?, scale.logical_to_physical(ICON) as u32))
    }

    /// And for its thumbnail.
    pub(super) fn thumbnail_request(&self, scale: DpiScale) -> Option<IconRequest> {
        let [width, height] = [FACE.0, FACE.1].map(|length| scale.logical_to_physical(length) as u32);
        Some(request(IconOf::Thumbnail { file: self.shown.thumbnail.clone()?, height }, width))
    }

    /// Draw it in `bounds`, `lit` with the pointer or the keyboard on it,
    /// `remove` with the pointer on its button.
    pub(super) fn draw(&self, context: &mut RenderContext<'_>, bounds: LogicalRect, ink: &CardInk<'_>, (lit, pressed, remove): (bool, bool, bool)) -> Result<(), RenderError> {
        let faint = ink.fainter(AWAY);
        let ink = if self.shown.away { &faint } else { ink };
        if lit {
            ink.fill_plate(context, bounds, SLOT_ROUND, pressed)?;
        }
        let strength = if self.shown.gone { GONE } else { 1.0 };
        self.draw_face(context, bounds, ink, strength)?;
        let line = |sides: f32, top: f32| LogicalRect { left: bounds.left + sides, top: bounds.top + top, right: bounds.right - sides, bottom: bounds.top + top + LINE };
        let main = if self.shown.gone { ink.quiet } else { ink.main };
        context.draw_text(&self.lines.0, NAME, line(TEXT_SIDES, NAME_TOP), main, TextAlignment::Center)?;
        let mut below = NAME_TOP + LINE;
        if let Some(second) = &self.lines.1 {
            context.draw_text(second, NAME, line(TEXT_SIDES, below), main, TextAlignment::Center)?;
            below += LINE;
        }
        let detail = if self.shown.gone { ink.main } else { ink.quiet };
        context.draw_text(&self.detail, DETAIL, line(DETAIL_SIDES, below + 1.0), detail, TextAlignment::Center)?;
        if lit {
            let button = remove_button(bounds);
            ink.fill_ground(context, button, REMOVE_ROUND)?;
            if remove {
                ink.fill_plate(context, button, REMOVE_ROUND, pressed)?;
            }
            ink.outline(context, button, REMOVE_ROUND)?;
            context.stroke_glyph(&CLOSE, within(button, REMOVE_GLYPH), ink.main, ink.finish())?;
        }
        Ok(())
    }

    /// Its thumbnail; until one comes and where none will, its icon, and
    /// without that what kind of thing it is.
    fn draw_face(&self, context: &mut RenderContext<'_>, bounds: LogicalRect, ink: &CardInk<'_>, strength: f32) -> Result<(), RenderError> {
        let left = (bounds.left + bounds.right - FACE.0) / 2.0;
        let top = bounds.top + FACE_TOP;
        let face = LogicalRect { left, top, right: left + FACE.0, bottom: top + FACE.1 };
        if let Some(request) = self.thumbnail_request(context.dpi_scale())
            && draw_thumbnail(context, request.key, face, ink, strength)?
        {
            return Ok(());
        }
        if let Some(request) = self.icon_request(context.dpi_scale())
            && context.draw_image(request.key, face, strength * ink.shown)?
        {
            return Ok(());
        }
        let glyph = if self.shown.folder { &FOLDER } else { &PAGE };
        let colour = ink.quiet.with_alpha(ink.quiet.alpha * strength);
        context.stroke_glyph(glyph, within(face, ICON - 8.0), colour, GlyphFinish::Round)
    }
}

fn request(of: IconOf, pixels: u32) -> IconRequest {
    IconRequest { key: icon_key(&of, pixels), of, pixels }
}

/// Draw the thumbnail under `key` in the middle of `face`, in its own
/// proportions, its corners as the skin has them, on a faint plate that shows
/// through its clear parts and inside an edge that sets it off a ground of its
/// own colour. Returns false, and draws nothing, when it is not here.
fn draw_thumbnail(context: &mut RenderContext<'_>, key: u64, face: LogicalRect, ink: &CardInk<'_>, strength: f32) -> Result<bool, RenderError> {
    let Some((width, height)) = context.image_size(key) else {
        return Ok(false);
    };
    let scale = context.dpi_scale();
    let pixel = scale.device_pixel();
    let (width, height) = (width as f32 * pixel, height as f32 * pixel);
    let left = scale.snap((face.left + face.right - width) / 2.0);
    let top = scale.snap((face.top + face.bottom - height) / 2.0);
    let bounds = LogicalRect { left, top, right: left + width, bottom: top + height };
    ink.fill_plate(context, bounds, THUMBNAIL_ROUND, false)?;
    context.fill_shape_with_image(&ink.shape(bounds, THUMBNAIL_ROUND), key, strength * ink.shown)?;
    ink.outline(context, bounds, THUMBNAIL_ROUND)?;
    Ok(true)
}

/// A box `side` wide in the middle of `bounds`.
fn within(bounds: LogicalRect, side: f32) -> LogicalRect {
    let (left, top) = ((bounds.left + bounds.right - side) / 2.0, (bounds.top + bounds.bottom - side) / 2.0);
    LogicalRect { left, top, right: left + side, bottom: top + side }
}

/// The button that takes the slot at `bounds` off the shelf.
pub(super) fn remove_button(bounds: LogicalRect) -> LogicalRect {
    let (away, side) = REMOVE;
    LogicalRect { left: bounds.right - away - side, top: bounds.top + away, right: bounds.right - away, bottom: bounds.top + away + side }
}
