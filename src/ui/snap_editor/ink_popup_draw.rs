//! The custom ink's popup as drawn: a raised plate 280 wide standing 4 under
//! the strip, its left 12 before the custom cell's and kept in the window.
//! Its first row holds the preview hexagon and the HEX field; under it come
//! the hue, saturation and lightness tracks, each after its label, then the
//! field's refusal while it shows one, and Pick from screen while Hexpick is
//! installed with Hexway. Each part records where it answers.

// -- Crate Imports --
use super::EditorView;
use super::ink_popup::{CHANNELS, CUSTOM_CELL};
use super::strip_cells::{centre_of, hexagon};
use super::target::EditorTarget;
use crate::config::BarStyle;
use crate::locale::Catalog;
use crate::render::theme::Palette;
use crate::render::{
    Error as RenderError, Fill, GlyphFinish, LogicalPoint, LogicalRect, LogicalSize, RenderContext, Shadow, Shape,
    TextAlignment, TextStyle,
};
use crate::ui::controls::{
    ButtonKind, ButtonState, FieldLook, TrackLook, draw_button, draw_seed_track, draw_text_field, track_stops,
};
use crate::ui::copy::{EDITOR_HEX_INVALID, EDITOR_PICK_FROM_SCREEN};
use crate::ui::glyphs::glyph_instruments::EYEDROPPER;
use crate::ui::settings::copy::{CHANNEL_HUE, CHANNEL_LIGHTNESS, CHANNEL_SATURATION};

/// The plate's width, the room inside it, and how far under the strip it
/// stands.
const WIDTH: f32 = 280.0;
const PADDING: f32 = 12.0;
const BELOW_STRIP: f32 = 4.0;
/// The preview's size, the gap after it, the field's height, and the room
/// under the first row.
const PREVIEW: (f32, f32) = (44.0, 38.0);
const PREVIEW_GAP: f32 = 12.0;
const FIELD: f32 = 28.0;
const HEAD_AFTER: f32 = 6.0;
/// The gap between rows, a track's row, its label's width and the gap after.
const ROW_GAP: f32 = 4.0;
const TRACK_ROW: f32 = 24.0;
const LABEL: f32 = 72.0;
const LABEL_GAP: f32 = 8.0;
/// The refusal's line, the Pick button's height and the room over it, its
/// glyph and the gap after the glyph.
const NOTE: f32 = 16.0;
const PICK: f32 = 32.0;
const PICK_OVER: f32 = 4.0;
const GLYPH: f32 = 16.0;
const GLYPH_GAP: f32 = 6.0;
/// The colours drawn along a track.
const STOPS: usize = 13;
/// The plate's corner.
const PLATE_RADIUS: f32 = 8.0;

/// Where the popup's parts sit.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct PopupBoxes {
    pub(super) plate: LogicalRect,
    pub(super) preview: LogicalRect,
    pub(super) field: LogicalRect,
    /// Each track's row, label included, and the track itself.
    pub(super) rows: [LogicalRect; 3],
    pub(super) tracks: [LogicalRect; 3],
    pub(super) note: Option<LogicalRect>,
    pub(super) pick: Option<LogicalRect>,
}

/// The popup under the custom `cell` of a strip ending at `strip_bottom`, in
/// a window of `window`, with Pick from screen when `pick` and the field's
/// refusal when `refused`.
pub(super) fn popup_boxes(cell: LogicalRect, strip_bottom: f32, window: LogicalSize, (pick, refused): (bool, bool)) -> PopupBoxes {
    let left = (cell.left - PADDING).min(window.width - WIDTH).max(0.0);
    let top = strip_bottom + BELOW_STRIP;
    let (inner_left, inner_right) = (left + PADDING, left + WIDTH - PADDING);
    let head = top + PADDING;
    let preview = LogicalRect { left: inner_left, top: head, right: inner_left + PREVIEW.0, bottom: head + PREVIEW.1 };
    let field_top = head + (PREVIEW.1 - FIELD) / 2.0;
    let field = LogicalRect { left: preview.right + PREVIEW_GAP, top: field_top, right: inner_right, bottom: field_top + FIELD };
    let first = preview.bottom + HEAD_AFTER + ROW_GAP;
    let rows: [LogicalRect; 3] = std::array::from_fn(|index| {
        let row_top = first + index as f32 * (TRACK_ROW + ROW_GAP);
        LogicalRect { left: inner_left, top: row_top, right: inner_right, bottom: row_top + TRACK_ROW }
    });
    let tracks = rows.map(|row| LogicalRect { left: row.left + LABEL + LABEL_GAP, ..row });
    let mut bottom = rows[2].bottom;
    let note = refused.then(|| {
        let note = LogicalRect { left: inner_left, top: bottom + ROW_GAP, right: inner_right, bottom: bottom + ROW_GAP + NOTE };
        bottom = note.bottom;
        note
    });
    let pick = pick.then(|| {
        let pick = LogicalRect { left: inner_left, top: bottom + ROW_GAP + PICK_OVER, right: inner_right, bottom: bottom + ROW_GAP + PICK_OVER + PICK };
        bottom = pick.bottom;
        pick
    });
    let plate = LogicalRect { left, top, right: left + WIDTH, bottom: bottom + PADDING };
    PopupBoxes { plate, preview, field, rows, tracks, note, pick }
}

impl EditorView {
    /// Draw the popup under the custom cell, when open, recording its parts.
    /// A strip that no longer shows the cell closes it.
    pub(super) fn draw_ink_popup(
        &mut self,
        context: &mut RenderContext<'_>,
        (palette, style, catalog): (&Palette, BarStyle, &Catalog),
        (strip, window): (LogicalRect, LogicalSize),
    ) -> Result<(), RenderError> {
        let Some(popup) = self.ink_popup.as_ref() else {
            return Ok(());
        };
        let Some(cell) = self.hits.iter().find(|(_, target)| *target == EditorTarget::Ink(CUSTOM_CELL)).map(|(bounds, _)| *bounds) else {
            self.ink_popup = None;
            return Ok(());
        };
        let boxes = popup_boxes(cell, strip.bottom, window, (self.offers_pick, popup.refused));
        let plate = match style {
            BarStyle::Premium => Shape::RoundedRect { bounds: boxes.plate, radius: PLATE_RADIUS },
            BarStyle::Console => Shape::Chamfer { bounds: boxes.plate, cut: PLATE_RADIUS },
        };
        let shadow = Shadow { offset: LogicalPoint { x: 0.0, y: 4.0 }, blur: 16.0, color: palette.shadow_key };
        context.draw_shadow(&[plate], shadow)?;
        context.fill_shape(&plate, Fill::Solid(palette.surface_raised))?;
        context.outline_shape(&plate, palette.stroke_strong)?;
        let preview = hexagon(centre_of(boxes.preview), PREVIEW);
        context.fill_shape(&preview, Fill::Solid(popup.colour().to_color()))?;
        context.outline_shape(&preview, palette.stroke_strong)?;
        let editing = (self.focus == Some(EditorTarget::InkHex)).then_some(&popup.field);
        let field = FieldLook { text: popup.field.text(), placeholder: "", editing, refused: popup.refused, disabled: false, lead: 0.0, scroll: 0.0 };
        draw_text_field(context, palette, style, boxes.field, &field)?;
        let labels = [CHANNEL_HUE, CHANNEL_SATURATION, CHANNEL_LIGHTNESS];
        for (index, (row, track)) in boxes.rows.iter().zip(boxes.tracks).enumerate() {
            let label = LogicalRect { right: row.left + LABEL, ..*row };
            context.draw_text(catalog.text(labels[index]), TextStyle::Caption, label, palette.text_secondary, TextAlignment::Leading)?;
            let stops = track_stops(popup.values, &CHANNELS, index, STOPS);
            let fraction = CHANNELS[index].fraction_of(popup.values[index]);
            draw_seed_track(context, palette, track, &TrackLook { stops: &stops, refused: &[], fraction, style })?;
        }
        if let Some(note) = boxes.note {
            context.draw_text(catalog.text(EDITOR_HEX_INVALID), TextStyle::Caption, note, palette.status_critical, TextAlignment::Leading)?;
        }
        if let Some(pick) = boxes.pick {
            self.draw_pick_button(context, (palette, style, catalog), pick)?;
        }
        self.hits.push((boxes.plate, EditorTarget::InkPopup));
        self.hits.push((boxes.field, EditorTarget::InkHex));
        self.hits.extend(boxes.tracks.iter().enumerate().map(|(index, track)| (*track, EditorTarget::InkTrack(index))));
        self.hits.extend(boxes.pick.map(|pick| (pick, EditorTarget::PickInk)));
        Ok(())
    }

    /// Pick from screen: a plain button with Hexpick's glyph before its word.
    fn draw_pick_button(
        &self,
        context: &mut RenderContext<'_>,
        (palette, style, catalog): (&Palette, BarStyle, &Catalog),
        pick: LogicalRect,
    ) -> Result<(), RenderError> {
        let (hovered, pressed) = self.is_hot(EditorTarget::PickInk);
        draw_button(context, palette, style, pick, "", ButtonKind::Plain, ButtonState { hovered, pressed, ..ButtonState::default() })?;
        let label = catalog.text(EDITOR_PICK_FROM_SCREEN);
        let width = context.measure_text(label, TextStyle::Caption).width.ceil();
        let left = ((pick.left + pick.right) - (GLYPH + GLYPH_GAP + width)) / 2.0;
        let middle = (pick.top + pick.bottom) / 2.0;
        let glyph = LogicalRect { left, top: middle - GLYPH / 2.0, right: left + GLYPH, bottom: middle + GLYPH / 2.0 };
        let finish = if style == BarStyle::Console { GlyphFinish::Square } else { GlyphFinish::Round };
        context.stroke_glyph(&EYEDROPPER, glyph, palette.text_primary, finish)?;
        let text = LogicalRect { left: glyph.right + GLYPH_GAP, right: pick.right, ..pick };
        context.draw_text(label, TextStyle::Caption, text, palette.text_primary, TextAlignment::Leading)
    }
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::{WIDTH, popup_boxes};
    use crate::render::{LogicalRect, LogicalSize};

    const CELL: LogicalRect = LogicalRect { left: 208.0, top: 46.0, right: 236.0, bottom: 74.0 };
    const WINDOW: LogicalSize = LogicalSize { width: 720.0, height: 480.0 };

    #[test]
    fn the_popup_stands_under_the_strip_12_before_the_cell_and_grows_for_pick_and_the_refusal() {
        let plain = popup_boxes(CELL, 84.0, WINDOW, (false, false));
        assert_eq!((plain.plate.left, plain.plate.top, plain.plate.width()), (196.0, 88.0, WIDTH));
        assert_eq!(plain.plate.height(), 152.0);
        assert_eq!((plain.preview.width(), plain.preview.height()), (44.0, 38.0));
        assert_eq!((plain.field.left, plain.field.height(), plain.field.right), (264.0, 28.0, 464.0));
        assert_eq!(plain.rows.map(|row| row.top), [148.0, 176.0, 204.0]);
        assert_eq!(plain.tracks[0].left, plain.rows[0].left + 80.0, "after the 72 label and its gap of 8");
        assert!(plain.pick.is_none() && plain.note.is_none());
        let pick = popup_boxes(CELL, 84.0, WINDOW, (true, false));
        assert_eq!(pick.plate.height(), 192.0);
        assert_eq!(pick.pick.map(|pick| (pick.height(), pick.width())), Some((32.0, 256.0)));
        let both = popup_boxes(CELL, 84.0, WINDOW, (true, true));
        assert_eq!(both.plate.height(), 212.0);
        assert!(both.note.zip(both.pick).is_some_and(|(note, pick)| note.bottom < pick.top));
    }

    #[test]
    fn the_popup_stays_inside_a_narrow_window() {
        let far = LogicalRect { left: 600.0, right: 628.0, ..CELL };
        let boxes = popup_boxes(far, 84.0, WINDOW, (true, false));
        assert_eq!(boxes.plate.right, WINDOW.width);
    }
}
