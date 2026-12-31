//! The Start button page's preview: the main bar's Start button in three
//! still views, at rest, pointed at and with Start open, each painted by the
//! bar's own painter, in the bar's colours, on a sample of the button as that bar last laid it out,
//! at true size, its name under it. The views sit side by side and wrap
//! where the window is narrow, and one wider than the room is drawn smaller,
//! to fit it. The button shows the look the page holds now,
//! letters typed and not yet applied among it. Without a main bar that drew,
//! a line stands in.

// -- Crate Imports --
use super::super::super::SettingsView;
use super::super::super::copy;
use super::super::super::model::SettingsModel;
use super::super::super::rows::RowId;
use super::glyph_grid::letters_of;
use super::look_with_icon;
use crate::config::{StartButtonLook, TileIcon};
use crate::render::theme::Palette;
use crate::render::{Error as RenderError, Fill, LogicalPoint, LogicalRect, RenderContext, TextAlignment, TextStyle};
use crate::ui::bar::{StartSample, StartView};
use crate::ui::widgets::StartPicture;

/// The views, in their order on the page.
const VIEWS: [StartView; 3] = [StartView::Rest, StartView::Pointed, StartView::Open];
/// The gap between two views, and the line naming one under it.
const VIEW_GAP: f32 = 16.0;
const NAME_LINE: f32 = 20.0;
/// The line standing in for the views.
const NONE_HEIGHT: f32 = 24.0;

/// How large a view `width` long is drawn in `room`: its true size, or what
/// fits, never larger.
fn fitted(width: f32, room: f32) -> f32 {
    if width > room && room > 0.0 { room / width } else { 1.0 }
}

/// How many views of `width` a line of `room` holds: one at the least.
fn per_line(width: f32, room: f32) -> usize {
    (((room + VIEW_GAP) / (width + VIEW_GAP)).floor() as usize).clamp(1, VIEWS.len())
}

/// Where view `index` of `size` stands in `bounds`, `per_line` to a line.
fn view_box(bounds: LogicalRect, (width, height): (f32, f32), per_line: usize, index: usize) -> LogicalRect {
    let (column, line) = ((index % per_line) as f32, (index / per_line) as f32);
    let left = bounds.left + column * (width + VIEW_GAP);
    let top = bounds.top + line * (height + NAME_LINE + VIEW_GAP);
    LogicalRect {
        left,
        top,
        right: left + width,
        bottom: top + height,
    }
}

/// The preview's height in `room`: its views' lines, or the line standing
/// in for them.
pub(super) fn preview_height(model: &SettingsModel, room: f32) -> f32 {
    let Some(slice) = model.start_slice else {
        return NONE_HEIGHT;
    };
    let view = slice.view();
    let factor = fitted(view.width(), room);
    let lines = VIEWS.len().div_ceil(per_line(view.width() * factor, room)) as f32;
    lines * (view.height() * factor + NAME_LINE) + (lines - 1.0) * VIEW_GAP
}

/// The look the preview shows: `committed`, or the letters `typed` in the
/// open field as applying them would leave it, when they are letters.
fn preview_look(committed: &StartButtonLook, typed: Option<&str>) -> StartButtonLook {
    match typed.and_then(letters_of) {
        Some(letters) => look_with_icon(committed, TileIcon::Letters(letters)),
        None => committed.clone(),
    }
}

impl SettingsView {
    /// Draw the preview in `bounds`, and note the picture it draws.
    pub(super) fn draw_bar_preview(
        &mut self,
        context: &mut RenderContext<'_>,
        palette: &Palette,
        bounds: LogicalRect,
    ) -> Result<(), RenderError> {
        let Some(slice) = self.model.start_slice else {
            let words = self.catalog.text(copy::START_PREVIEW_NONE);
            return context.draw_text(words, TextStyle::Body, bounds, palette.text_tertiary, TextAlignment::Leading);
        };
        let typed = self
            .field
            .as_ref()
            .filter(|field| field.row == Some(RowId::StartButtonLetters))
            .map(|field| field.edit.text().to_owned())
            .filter(|_| self.note.as_ref().is_none_or(|(row, _)| *row != RowId::StartButtonLetters));
        let look = preview_look(&self.model.settings.look.start_button, typed.as_deref());
        let mut sample = StartSample::new(&slice, self.catalog);
        sample.set_picture(StartPicture::of(&look));
        let view = slice.view();
        let factor = fitted(view.width(), bounds.width());
        if let Some(request) = sample.wanted_picture(context.dpi_scale().reduced(factor)) {
            self.want_picture(request);
        }
        let bar_palette = self.model.colours.bar;
        let size = (view.width() * factor, view.height() * factor);
        let per_line = per_line(size.0, bounds.width());
        let origin = LogicalPoint { x: view.left, y: view.top };
        for (index, shown) in VIEWS.into_iter().enumerate() {
            let cell = view_box(bounds, size, per_line, index);
            let frame = self.plate(cell, 8.0);
            context.fill_shape(&frame, Fill::Solid(bar_palette.surface_base))?;
            let inner = LogicalRect {
                left: cell.left / factor,
                top: cell.top / factor,
                right: cell.right / factor,
                bottom: cell.bottom / factor,
            };
            context.with_reduced(factor, |context| {
                context.with_viewport(inner, origin, |context| sample.paint(context, &bar_palette, shown))
            })?;
            context.outline_shape(&frame, palette.stroke_subtle)?;
            let name = LogicalRect {
                top: cell.bottom + 2.0,
                bottom: cell.bottom + NAME_LINE,
                ..cell
            };
            let words = self.catalog.text(copy::START_VIEW_NAMES[index]);
            context.draw_text(words, TextStyle::Label, name, palette.text_tertiary, TextAlignment::Leading)?;
        }
        Ok(())
    }
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::{fitted, per_line, preview_look, view_box};
    use crate::config::{StartButtonLook, StartButtonMode, StartButtonSearch, TileIcon};
    use crate::render::LogicalRect;

    #[test]
    fn the_views_sit_side_by_side_and_wrap_where_the_room_runs_out() {
        assert_eq!(per_line(56.0, 600.0), 3);
        assert_eq!(per_line(260.0, 600.0), 2);
        assert_eq!(per_line(260.0, 100.0), 1, "one at the least");
        assert_eq!(per_line(200.0, 616.0), 2, "three need their gaps too");
        assert_eq!(per_line(200.0, 632.0), 3);
        let bounds = LogicalRect { left: 10.0, top: 20.0, right: 610.0, bottom: 400.0 };
        let third = view_box(bounds, (260.0, 48.0), 2, 2);
        assert_eq!((third.left, third.top), (10.0, 20.0 + 48.0 + 20.0 + 16.0), "the third opens the next line");
    }

    #[test]
    fn a_view_wider_than_the_room_is_drawn_smaller_and_none_larger() {
        assert_eq!(fitted(200.0, 408.0), 1.0);
        assert_eq!(fitted(408.0, 408.0), 1.0);
        for width in [409.0, 640.0, 1920.0] {
            let factor = fitted(width, 408.0);
            assert!(factor < 1.0 && (width * factor - 408.0).abs() < 0.01, "{width}");
            assert_eq!(per_line(width * factor, 408.0), 1);
        }
    }

    #[test]
    fn typed_letters_show_as_applying_them_would_and_anything_else_shows_the_button_as_written() {
        let committed = StartButtonLook {
            mode: StartButtonMode::Logo,
            icon: None,
            focus: (50, 50),
            zoom: 100,
            underline: true,
            search: StartButtonSearch::WhenRoom,
        };
        let typed = preview_look(&committed, Some(" Hx "));
        assert_eq!((typed.mode, typed.icon), (StartButtonMode::Icon, Some(TileIcon::Letters("Hx".to_owned()))));
        assert_eq!(preview_look(&committed, Some("Hex")), committed, "refused");
        assert_eq!(preview_look(&committed, Some("  ")), committed, "blank");
        assert_eq!(preview_look(&committed, None), committed);
        let filling = StartButtonLook { mode: StartButtonMode::Fill, ..committed };
        assert_eq!(preview_look(&filling, Some("A")).mode, StartButtonMode::Icon, "letters never fill");
    }
}
