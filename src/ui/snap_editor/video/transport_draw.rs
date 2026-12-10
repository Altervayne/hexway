//! The dock's transport row as drawn: the readout at the left (the current
//! time, and from 880 DIPs the length after it), frame back, play or pause
//! and frame forward centred, and at the right the mute toggle, the Mark
//! start and Mark end buttons and Cut (`cut_draw`). Mute is off for a
//! recording with no sound, and Cut until a part is selected. Each part
//! records where it answers; what a press on one does is the transport's,
//! not drawn here.

// -- Crate Imports --
use super::cut_draw::{cut_words, dock_words};
use super::dock::{DockBoxes, dock_boxes};
use super::readout::time_text;
use crate::config::BarStyle;
use crate::locale::Catalog;
use crate::render::theme::Palette;
use crate::render::{Error as RenderError, Fill, GlyphFinish, LogicalRect, RenderContext, TextAlignment, TextStyle};
use crate::screen_tools::Document;
use crate::ui::controls::{PressLook, centred_box, control_plate, draw_icon_button};
use crate::ui::copy::VIDEO_TOTAL;
use crate::ui::glyphs::status_glyphs::PAUSE;
use crate::ui::glyphs::video_glyphs::{PLAY, STEP_BACK, STEP_FORWARD, VOLUME, VOLUME_OFF};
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
    /// Set the cut's in point, or its out point, at the playhead.
    MarkStart,
    MarkEnd,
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
        let cut = cut_words(catalog, video.selected_len());
        let words = dock_words(&|text, text_style| context.measure_text(text, text_style).width, catalog, &cut);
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
        self.draw_point_buttons(context, parts, &boxes, (video.cut_in, video.cut_out))?;
        self.draw_cut(context, (palette, style), (boxes.cut, &cut, boxes.tier), video.selected().is_some())?;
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
        // On whole DIPs, so the glyph's half-unit edges fall where the grid
        // puts them rather than wherever the cell's centre lands.
        let glyph_box = centred_box(cell, GLYPH);
        let glyph_box = LogicalRect {
            left: glyph_box.left.round(),
            top: glyph_box.top.round(),
            right: glyph_box.left.round() + GLYPH,
            bottom: glyph_box.top.round() + GLYPH,
        };
        if playing {
            // Pause's two bars are filled only: an outline would close the
            // gap between them and round them into one blur.
            context.fill_glyph(&PAUSE, glyph_box, palette.on_accent)?;
        } else {
            let finish = if style == BarStyle::Console { GlyphFinish::Square } else { GlyphFinish::Round };
            context.fill_glyph(&PLAY, glyph_box, palette.on_accent)?;
            context.stroke_glyph(&PLAY, glyph_box, palette.on_accent, finish)?;
        }
        self.hits.push((cell, target));
        Ok(())
    }
}
