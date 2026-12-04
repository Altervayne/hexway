//! The dock's transport row as drawn: the readout at the left (the current
//! time, and from 880 DIPs the length after it), frame back, play or pause
//! and frame forward centred, and at the right the mute toggle, the in and
//! out times with their keys, and Cut. Mute is off for a recording with no
//! sound, and Cut until both points are set. Each part records where it
//! answers; what a press on one does is the transport's, not drawn here.

// -- Crate Imports --
use super::dock::{CUT_GLYPH, DockBoxes, DockWords, PointBoxes, dock_boxes};
use super::readout::{empty_time, time_text};
use crate::config::BarStyle;
use crate::locale::{Catalog, TextKey};
use crate::render::theme::Palette;
use crate::render::{Error as RenderError, Fill, GlyphFinish, LogicalRect, RenderContext, Shape, TextAlignment, TextStyle};
use crate::screen_tools::Document;
use crate::ui::controls::{PressLook, centred_box, control_plate, draw_icon_button, draw_keycap};
use crate::ui::copy::{VIDEO_CUT, VIDEO_KEY_IN, VIDEO_KEY_OUT, VIDEO_TOTAL};
use crate::ui::glyphs::status_glyphs::PAUSE;
use crate::ui::glyphs::video_glyphs::{PLAY, SCISSORS, STEP_BACK, STEP_FORWARD, VOLUME, VOLUME_OFF};
use crate::ui::snap_editor::EditorView;
use crate::ui::snap_editor::draw::rule_ink;
use crate::ui::snap_editor::target::EditorTarget;

/// A glyph's side in the row, and the room between the readout's current
/// time and the length after it.
const GLYPH: f32 = 20.0;
const TOTAL_LEAD: f32 = 4.0;

/// A control of the transport row.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TransportPart {
    FrameBack,
    PlayPause,
    FrameForward,
    Mute,
    Cut,
}

impl EditorView {
    /// Draw the dock in `dock`, whose right edge is the window's: its
    /// hairline, the transport row and the timeline.
    pub(in crate::ui::snap_editor) fn draw_dock(
        &mut self,
        context: &mut RenderContext<'_>,
        (palette, style, catalog): (&Palette, BarStyle, &Catalog),
        dock: LogicalRect,
        document: &Document,
    ) -> Result<(), RenderError> {
        let Some(video) = self.video.clone() else {
            return Ok(());
        };
        let scale = context.dpi_scale();
        let top = scale.snap(dock.top);
        context.fill_rect(LogicalRect { top, bottom: top + scale.device_pixel(), ..dock }, rule_ink(palette, style))?;
        let measure = |text: &str, text_style| context.measure_text(text, text_style).width;
        let words = DockWords {
            time: measure(&time_text(0, catalog.decimal()), TextStyle::Caption),
            key_in: measure(catalog.text(VIDEO_KEY_IN), TextStyle::Label),
            key_out: measure(catalog.text(VIDEO_KEY_OUT), TextStyle::Label),
            cut: measure(catalog.text(VIDEO_CUT), TextStyle::Caption),
        };
        let boxes = dock_boxes(dock, &words);
        let duration = document.kept().map_or(0, |kept| kept.duration_ms());
        let parts = (palette, style, catalog);
        self.draw_readout(context, parts, &boxes, (video.playhead_ms, duration))?;
        let buttons = [
            (boxes.back, &STEP_BACK, TransportPart::FrameBack),
            (boxes.forward, &STEP_FORWARD, TransportPart::FrameForward),
            (boxes.mute, if video.silent || video.muted { &VOLUME_OFF } else { &VOLUME }, TransportPart::Mute),
        ];
        for (bounds, glyph, part) in buttons {
            let disabled = part == TransportPart::Mute && video.silent;
            let target = EditorTarget::Transport(part);
            let (hovered, pressed) = self.is_hot(target);
            draw_icon_button(context, palette, style, bounds, (glyph, GLYPH, palette.text_secondary), PressLook { hovered, pressed, disabled })?;
            if !disabled {
                self.hits.push((bounds, target));
            }
        }
        self.draw_play(context, (palette, style), boxes.play, video.playing)?;
        if let Some(divider) = boxes.divider {
            let line = LogicalRect { left: (divider.left + divider.right) / 2.0, right: (divider.left + divider.right) / 2.0 + scale.device_pixel(), ..divider };
            context.fill_rect(line, rule_ink(palette, style))?;
        }
        let ready = matches!((video.cut_in, video.cut_out), (Some(from), Some(to)) if from < to);
        for (point, key, time) in [(boxes.mark_in, VIDEO_KEY_IN, video.cut_in), (boxes.mark_out, VIDEO_KEY_OUT, video.cut_out)] {
            self.draw_point(context, parts, (&point, key, time), boxes.wide)?;
        }
        self.draw_cut(context, parts, boxes.cut, ready)?;
        self.draw_timeline(context, (palette, style, catalog), boxes.timeline, document)
    }

    /// The current time, and after it the length when the window is wide.
    fn draw_readout(
        &self,
        context: &mut RenderContext<'_>,
        (palette, _, catalog): (&Palette, BarStyle, &Catalog),
        boxes: &DockBoxes,
        (playhead_ms, duration_ms): (u64, u64),
    ) -> Result<(), RenderError> {
        let current = time_text(playhead_ms, catalog.decimal());
        let row = LogicalRect { left: boxes.readout.left, right: boxes.readout.right, ..boxes.transport };
        context.draw_text(&current, TextStyle::Body, row, palette.text_primary, TextAlignment::Leading)?;
        if boxes.wide {
            let length = catalog.fill(VIDEO_TOTAL, [&time_text(duration_ms, catalog.decimal())]);
            let left = row.left + context.measure_text(&current, TextStyle::Body).width.ceil() + TOTAL_LEAD;
            context.draw_text(&length, TextStyle::Body, LogicalRect { left, ..row }, palette.text_secondary, TextAlignment::Leading)?;
        }
        Ok(())
    }

    /// The primary cell: play, or pause while it plays, on the accent.
    fn draw_play(
        &mut self,
        context: &mut RenderContext<'_>,
        (palette, style): (&Palette, BarStyle),
        cell: LogicalRect,
        playing: bool,
    ) -> Result<(), RenderError> {
        let target = EditorTarget::Transport(TransportPart::PlayPause);
        let (hovered, pressed) = self.is_hot(target);
        let fill = match (pressed, hovered) {
            (true, _) => palette.accent_pressed,
            (false, true) => palette.accent_hover,
            _ => palette.accent,
        };
        context.fill_shape(&control_plate(style, cell, 6.0), Fill::Solid(fill))?;
        let glyph = if playing { &PAUSE } else { &PLAY };
        let finish = if style == BarStyle::Console { GlyphFinish::Square } else { GlyphFinish::Round };
        context.fill_glyph(glyph, centred_box(cell, GLYPH), palette.on_accent)?;
        context.stroke_glyph(glyph, centred_box(cell, GLYPH), palette.on_accent, finish)?;
        self.hits.push((cell, target));
        Ok(())
    }

    /// A cut point: its key, a block when wide, and its time, or the empty
    /// time while it is not set.
    fn draw_point(
        &self,
        context: &mut RenderContext<'_>,
        (palette, style, catalog): (&Palette, BarStyle, &Catalog),
        (point, key, time): (&PointBoxes, TextKey, Option<u64>),
        wide: bool,
    ) -> Result<(), RenderError> {
        let middle = (point.whole.top + point.whole.bottom) / 2.0;
        let letter = catalog.text(key);
        if wide {
            draw_keycap(context, palette, style, letter, point.key.left, middle, false)?;
        } else {
            context.draw_text(letter, TextStyle::Label, point.key, palette.text_secondary, TextAlignment::Center)?;
        }
        let (words, ink) = match time {
            Some(ms) => (time_text(ms, catalog.decimal()), palette.text_primary),
            None => (empty_time(catalog.decimal()), palette.text_disabled),
        };
        context.draw_text(&words, TextStyle::Caption, point.time, ink, TextAlignment::Leading)
    }

    /// Cut: scissors and its word on a plate, off until both points are set.
    fn draw_cut(
        &mut self,
        context: &mut RenderContext<'_>,
        (palette, style, catalog): (&Palette, BarStyle, &Catalog),
        bounds: LogicalRect,
        ready: bool,
    ) -> Result<(), RenderError> {
        let target = EditorTarget::Transport(TransportPart::Cut);
        let (hovered, pressed) = self.is_hot(target);
        let plate: Shape = control_plate(style, bounds, 6.0);
        let (fill, outline, ink) = match (ready, pressed, hovered) {
            (false, _, _) => (None, palette.stroke_subtle, palette.text_disabled),
            (true, true, _) => (Some(palette.surface_pressed), palette.stroke_strong, palette.text_primary),
            (true, false, true) => (Some(palette.plate_hover), palette.stroke_strong, palette.text_primary),
            (true, false, false) => (Some(palette.surface_control), palette.stroke_strong, palette.text_primary),
        };
        if let Some(fill) = fill {
            context.fill_shape(&plate, Fill::Solid(fill))?;
        }
        context.outline_shape(&plate, outline)?;
        let middle = (bounds.top + bounds.bottom) / 2.0;
        let glyph = LogicalRect { left: bounds.left + 12.0, top: middle - CUT_GLYPH / 2.0, right: bounds.left + 12.0 + CUT_GLYPH, bottom: middle + CUT_GLYPH / 2.0 };
        let finish = if style == BarStyle::Console { GlyphFinish::Square } else { GlyphFinish::Round };
        context.stroke_glyph(&SCISSORS, glyph, ink, finish)?;
        let word = LogicalRect { left: glyph.right + 6.0, right: bounds.right - 12.0, ..bounds };
        context.draw_text(catalog.text(VIDEO_CUT), TextStyle::Caption, word, ink, TextAlignment::Leading)?;
        if ready {
            self.hits.push((bounds, target));
        }
        Ok(())
    }
}
