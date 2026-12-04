//! The status bar of a recording being exported, and the link it keeps
//! after. While an export runs the bar is its own: the percent at the left, a
//! 4 DIP accent bar after it and Cancel at the right end, in place of the
//! size, the cuts and the zoom; a close or a quit asks in it (`export_ask`).
//! The title bar, strip, rail, picture and dock sit under the shared scrim,
//! the title bar's Close alone left lit and answering. Once the export ended
//! the line it left keeps its link after it: Retry when nothing was written,
//! Show in folder when a file was.

// -- Crate Imports --
use super::export_ask::StopAsk;
use crate::config::BarStyle;
use crate::locale::Catalog;
use crate::render::theme::Palette;
use crate::render::{Error as RenderError, Fill, LogicalRect, RenderContext, Shape, TextAlignment, TextStyle};
use crate::ui::copy::{EDITOR_CANCEL, SNAP_SHOW_IN_FOLDER, VIDEO_EXPORTING, VIDEO_RETRY};
use crate::ui::snap_editor::EditorView;
use crate::ui::snap_editor::layout::EditorFrame;
use crate::ui::snap_editor::target::{CaptionPart, EditorTarget};

/// The room at the status bar's ends and between its parts.
pub(super) const INSET: f32 = 16.0;
const GAP: f32 = 16.0;
const TRACK_HEIGHT: f32 = 4.0;
/// A link's height and the room either side of its word.
const LINK_HEIGHT: f32 = 24.0;
const LINK_PADDING: f32 = 6.0;
/// The room between a line and the link after it.
pub(in crate::ui::snap_editor) const TAIL_LEAD: f32 = 8.0;

/// What a press on the export's part of the status bar asks.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ExportAct {
    /// Stop the export, with nothing written.
    Cancel,
    /// The question's answers: go on exporting, or stop and close.
    Keep,
    Stop,
    /// Run the export again; open the folder of the file it wrote.
    Retry,
    ShowInFolder,
}

/// What the chrome shows of an export under way: how far it is, and the
/// question a close asked, while it shows.
#[derive(Clone, Copy, Debug)]
pub(super) struct ExportShown {
    pub(super) percent: u32,
    pub(super) ask: Option<StopAsk>,
}

/// Where the progress sits in the status bar: its percent, its bar and Cancel.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct ProgressBoxes {
    pub(super) text: LogicalRect,
    pub(super) track: LogicalRect,
    pub(super) cancel: LogicalRect,
}

/// The progress in `status`: the percent `text_width` across, Cancel
/// `cancel_width` across at the right inset, and the bar between them.
pub(super) fn progress_boxes(status: LogicalRect, text_width: f32, cancel_width: f32) -> ProgressBoxes {
    let middle = (status.top + status.bottom) / 2.0;
    let cancel = LogicalRect {
        left: status.right - INSET - cancel_width,
        top: middle - LINK_HEIGHT / 2.0,
        right: status.right - INSET,
        bottom: middle + LINK_HEIGHT / 2.0,
    };
    let text = LogicalRect { left: status.left + INSET, right: status.left + INSET + text_width, ..status };
    let track = LogicalRect { left: text.right + GAP, top: middle - TRACK_HEIGHT / 2.0, right: cancel.left - GAP, bottom: middle + TRACK_HEIGHT / 2.0 };
    ProgressBoxes { text, track, cancel }
}

/// The width a link with `word` takes.
pub(in crate::ui::snap_editor) fn link_width(context: &RenderContext<'_>, word: &str) -> f32 {
    context.measure_text(word, TextStyle::Caption).width.ceil() + LINK_PADDING * 2.0
}

impl EditorView {
    /// An export begins: the bar shows its progress, what the last one said
    /// goes, and the menus and the pointer's hold let go.
    pub fn begin_export(&mut self) {
        let Some(video) = self.video.as_mut() else {
            return;
        };
        (video.export, video.tail) = (Some(ExportShown { percent: 0, ask: None }), None);
        (self.menu_open, self.zoom_menu_open, self.hover, self.pressed, self.focus) = (false, false, None, None, None);
        self.outcome = None;
        self.close_ink_popup();
    }

    /// The export has written `percent`. Whether the bar changed.
    pub fn set_export_percent(&mut self, percent: u32) -> bool {
        let Some(export) = self.video.as_mut().and_then(|video| video.export.as_mut()) else {
            return false;
        };
        std::mem::replace(&mut export.percent, percent.min(100)) != percent.min(100)
    }

    /// The export ended: the status bar is its own again.
    pub fn end_export(&mut self) {
        if let Some(video) = self.video.as_mut() {
            video.export = None;
        }
    }

    /// Whether an export runs: the window is under the scrim.
    pub fn is_exporting(&self) -> bool {
        self.video.as_ref().is_some_and(|video| video.export.is_some())
    }

    /// The link after the status line, or none. Whether the view changed.
    pub fn set_export_tail(&mut self, tail: Option<ExportAct>) -> bool {
        self.video.as_mut().is_some_and(|video| std::mem::replace(&mut video.tail, tail) != tail)
    }

    /// Replace is offered while the recording is still the file it was
    /// opened as. Whether the view changed.
    pub fn set_replace_offered(&mut self, offered: bool) -> bool {
        self.video.as_mut().is_some_and(|video| std::mem::replace(&mut video.replace_offered, offered) != offered)
    }

    /// The playhead, which a player started again resumes at; none for a still.
    pub fn playhead_ms(&self) -> Option<u64> {
        self.video.as_ref().map(|video| video.playhead_ms)
    }

    /// The link and its word after the status line, when there is one.
    pub(in crate::ui::snap_editor) fn tail_word<'a>(&self, catalog: &'a Catalog) -> Option<(ExportAct, &'a str)> {
        let act = self.video.as_ref()?.tail?;
        Some((act, catalog.text(if act == ExportAct::Retry { VIDEO_RETRY } else { SNAP_SHOW_IN_FOLDER })))
    }

    /// Draw the status bar of an export in `status`: its progress, or the
    /// question a close asked.
    pub(in crate::ui::snap_editor) fn draw_export_bar(
        &mut self,
        context: &mut RenderContext<'_>,
        (palette, style, catalog): (&Palette, BarStyle, &Catalog),
        status: LogicalRect,
    ) -> Result<(), RenderError> {
        let Some(export) = self.video.as_ref().and_then(|video| video.export) else {
            return Ok(());
        };
        if let Some(ask) = export.ask {
            return self.draw_stop_ask(context, (palette, style, catalog), (status, ask));
        }
        let (word, widest) = (catalog.text(EDITOR_CANCEL), catalog.fill(VIDEO_EXPORTING, ["100"]));
        let text_width = context.measure_text(&widest, TextStyle::Caption).width.ceil();
        let boxes = progress_boxes(status, text_width, link_width(context, word));
        let said = catalog.fill(VIDEO_EXPORTING, [&export.percent.to_string()]);
        context.draw_text(&said, TextStyle::Caption, boxes.text, palette.text_primary, TextAlignment::Leading)?;
        context.fill_rect(boxes.track, palette.meter_track)?;
        let filled = LogicalRect { right: boxes.track.left + boxes.track.width() * export.percent as f32 / 100.0, ..boxes.track };
        context.fill_rect(filled, palette.accent)?;
        self.draw_link(context, (palette, style), (EditorTarget::Export(ExportAct::Cancel), word, boxes.cancel))
    }

    /// Draw the link after the status line, its word `width` across, from
    /// `left` in `status`.
    pub(in crate::ui::snap_editor) fn draw_tail(
        &mut self,
        context: &mut RenderContext<'_>,
        (palette, style): (&Palette, BarStyle),
        status: LogicalRect,
        (act, word, left, width): (ExportAct, &str, f32, f32),
    ) -> Result<(), RenderError> {
        let middle = (status.top + status.bottom) / 2.0;
        let bounds = LogicalRect { left, top: middle - LINK_HEIGHT / 2.0, right: left + width, bottom: middle + LINK_HEIGHT / 2.0 };
        self.draw_link(context, (palette, style), (EditorTarget::Export(act), word, bounds))
    }

    /// One text link: its plate under the pointer, its word, its place.
    fn draw_link(
        &mut self,
        context: &mut RenderContext<'_>,
        (palette, style): (&Palette, BarStyle),
        (target, word, bounds): (EditorTarget, &str, LogicalRect),
    ) -> Result<(), RenderError> {
        let (hovered, pressed) = self.is_hot(target);
        if hovered || pressed {
            let plate = match style {
                BarStyle::Premium => Shape::RoundedRect { bounds, radius: 4.0 },
                BarStyle::Console => Shape::Rect(bounds),
            };
            context.fill_shape(&plate, Fill::Solid(palette.surface_control))?;
        }
        let ink = if hovered || pressed { palette.text_primary } else { palette.text_secondary };
        context.draw_text(word, TextStyle::Caption, bounds, ink, TextAlignment::Center)?;
        self.hits.push((bounds, target));
        Ok(())
    }

    /// Put everything above the status bar under the scrim but the title
    /// bar's Close, and let only Close answer there.
    pub(in crate::ui::snap_editor) fn draw_export_scrim(
        &mut self,
        context: &mut RenderContext<'_>,
        palette: &Palette,
        frame: &EditorFrame,
    ) -> Result<(), RenderError> {
        let lit = EditorTarget::Caption(CaptionPart::Close);
        let Some(close) = self.hits.iter().find(|(_, target)| *target == lit).map(|(bounds, _)| *bounds) else {
            return Ok(());
        };
        context.fill_rect(LogicalRect { right: close.left, ..frame.title }, palette.scrim)?;
        context.fill_rect(LogicalRect { top: frame.title.bottom, bottom: frame.status.top, ..frame.title }, palette.scrim)?;
        self.hits.retain(|(_, target)| *target == lit);
        Ok(())
    }
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::{INSET, progress_boxes};
    use crate::render::LogicalRect;

    #[test]
    fn the_progress_is_a_percent_then_a_4_dip_bar_filling_the_room_then_cancel_16_from_the_right() {
        let status = LogicalRect { left: 0.0, top: 568.0, right: 720.0, bottom: 600.0 };
        let boxes = progress_boxes(status, 100.0, 52.0);
        assert_eq!((boxes.text.left, boxes.cancel.right), (INSET, 704.0));
        assert_eq!(boxes.cancel.width(), 52.0);
        assert_eq!((boxes.track.left, boxes.track.right), (132.0, 636.0), "16 after the percent, 16 before Cancel");
        assert_eq!((boxes.track.top, boxes.track.bottom), (582.0, 586.0), "4 tall, centred on the bar");
        assert_eq!((boxes.cancel.top, boxes.cancel.bottom), (572.0, 596.0));
    }
}
