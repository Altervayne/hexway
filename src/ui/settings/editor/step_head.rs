//! A step's row in the editor window: its number in the layout stage's own
//! badge, so a row and its zone read as one (both in the accent while the
//! step is open), a word for its station during a run of the routine
//! (whoever started it), and the chevron that opens or closes it, the whole
//! row answering. Under a step the run paused on, Retry, Skip and Stop, as
//! on the run chip. The running line's accent rail.

// -- Crate Imports --
use super::model::EditorModel;
use super::rows::EditorRow;
use crate::locale::TextKey;
use crate::render::theme::Palette;
use crate::render::{Error as RenderError, Fill, LogicalRect, RenderContext, TextAlignment, TextStyle};
use crate::ui::StationState;
use crate::ui::controls::{ButtonKind, SMALL_BUTTON_HEIGHT, button_width, draw_focus_ring};
use crate::ui::glyphs::glyph_tools;
use crate::ui::run_chip::draw_stations;
use crate::ui::settings::SettingsView;
use crate::ui::settings::content_draw::shifted;
use crate::ui::settings::copy;
use crate::ui::settings::layout::RowLayout;
use crate::ui::settings::row_controls::RowButton;
use crate::ui::settings::rows::RowId;
use crate::ui::settings::target::Target;

/// The badge a step's number sits in, and the room its text keeps after it.
pub(in crate::ui) const BADGE_ROOM: f32 = 36.0;
const BADGE_WIDTH: f32 = 24.0;
const BADGE_HEIGHT: f32 = 18.0;
/// The chevron's cell at a step row's end.
const CHEVRON_CELL: f32 = 28.0;
const STATION_GAP: f32 = 8.0;

/// The station of the step at `index` during a run of the open routine, and
/// its word: `None` while no run of it is under way.
pub(in crate::ui) fn station_of(model: &EditorModel, index: usize) -> Option<(StationState, TextKey)> {
    let run = model.open_run().filter(|run| run.running)?;
    let state = *run.stations.get(index)?;
    let word = match state {
        StationState::Failed if run.paused.is_some() && run.at == index => copy::STATION_PAUSED,
        StationState::Pending => copy::STATION_WAITING,
        StationState::Running => copy::STATION_RUNNING,
        StationState::Done => copy::STATION_DONE,
        StationState::Failed => copy::STATION_FAILED,
    };
    Some((state, word))
}

/// The room a step row's end takes: its station's word, when it has one,
/// and the chevron.
pub(in crate::ui) fn step_head_width(model: &EditorModel, id: RowId, measure: &dyn Fn(&str) -> f32, catalog: &crate::locale::Catalog) -> f32 {
    let station = match id {
        RowId::Editor(EditorRow::Step(index)) => station_of(model, index),
        _ => None,
    };
    let word = station.map_or(0.0, |(_, word)| 4.0 + STATION_GAP + measure(catalog.text(word)).ceil() + 12.0);
    word + CHEVRON_CELL
}

impl SettingsView {
    /// A step row's badge, station and chevron, `bounds` being its end's.
    pub(in crate::ui) fn draw_step_head(
        &mut self,
        context: &mut RenderContext<'_>,
        palette: &Palette,
        row: &RowLayout,
        bounds: LogicalRect,
    ) -> Result<(), RenderError> {
        let RowId::Editor(EditorRow::Step(index)) = row.spec.id else {
            return Ok(());
        };
        let by = bounds.top - row.control.top;
        let whole = shifted(row.bounds, by);
        let target = Target::StepRow(index);
        let editor = &self.model.editor;
        let open = editor
            .step(index)
            .is_some_and(|step| editor.view.expanded.as_deref() == Some(step.keys.section.as_str()));
        let plate = LogicalRect {
            left: whole.left + 4.0,
            top: whole.top + 4.0,
            right: whole.right - 4.0,
            bottom: whole.bottom - 4.0,
        };
        if !open && (self.hover == Some(target) || self.pressed == Some(target)) {
            context.fill_shape(&self.plate(plate, 6.0), Fill::Solid(palette.surface_control))?;
        }
        if self.shows_focus(target) {
            draw_focus_ring(context, palette, self.style, plate, 8.0)?;
        }
        let label = shifted(row.label_box, by);
        let center = ((label.top + label.bottom) / 2.0).round();
        let badge = LogicalRect {
            left: whole.left + 16.0,
            top: center - BADGE_HEIGHT / 2.0,
            right: whole.left + 16.0 + BADGE_WIDTH,
            bottom: center + BADGE_HEIGHT / 2.0,
        };
        self.draw_step_badge(context, palette, badge, (index, open))?;
        let mut left = bounds.left;
        if let Some((state, word)) = station_of(&self.model.editor, index) {
            let middle = (bounds.top + bounds.bottom) / 2.0;
            draw_stations(context, palette, &[state], left + 4.0, 4.0, middle)?;
            let ink = match state {
                StationState::Running => palette.accent,
                StationState::Failed => palette.status_critical,
                StationState::Pending => palette.text_tertiary,
                StationState::Done => palette.text_secondary,
            };
            let words = LogicalRect {
                left: left + 8.0 + STATION_GAP,
                right: bounds.right - CHEVRON_CELL,
                ..bounds
            };
            context.draw_text(self.catalog.text(word), TextStyle::Caption, words, ink, TextAlignment::Leading)?;
            left = words.right;
        }
        let middle = ((bounds.top + bounds.bottom) / 2.0).round();
        let chevron = LogicalRect {
            left: left.max(bounds.right - CHEVRON_CELL) + 7.0,
            top: middle - 7.0,
            right: bounds.right - 7.0,
            bottom: middle + 7.0,
        };
        let glyph = if open { &glyph_tools::CHEVRON_UP } else { &glyph_tools::CHEVRON_DOWN };
        context.stroke_glyph(glyph, chevron, palette.text_secondary, self.finish())?;
        self.hits.push((whole, target));
        Ok(())
    }

    /// A step's number in its badge: in the accent while the step is open.
    pub(in crate::ui) fn draw_step_badge(
        &self,
        context: &mut RenderContext<'_>,
        palette: &Palette,
        badge: LogicalRect,
        (index, open): (usize, bool),
    ) -> Result<(), RenderError> {
        let (fill, edge, ink) = if open {
            (palette.accent_wash_strong, palette.accent, palette.accent)
        } else {
            (palette.surface_control, palette.stroke_strong, palette.text_primary)
        };
        context.fill_shape(&self.plate(badge, 4.0), Fill::Solid(fill))?;
        context.outline_shape(&self.plate(badge, 4.0), edge)?;
        let number = format!("{:02}", index + 1);
        context.draw_text(&number, TextStyle::Label, badge, ink, TextAlignment::Center)
    }

    /// Retry, Skip and Stop under the step the run paused on, in `bounds`.
    pub(in crate::ui) fn draw_pause_answers(
        &mut self,
        context: &mut RenderContext<'_>,
        palette: &Palette,
        bounds: LogicalRect,
        index: usize,
    ) -> Result<(), RenderError> {
        let mut left = bounds.left;
        for (place, label) in [copy::RETRY_BUTTON, copy::SKIP_BUTTON, copy::STOP_BUTTON].into_iter().enumerate() {
            let label = self.catalog.text(label);
            let width = button_width(context, label, true);
            let cell = LogicalRect {
                left,
                top: bounds.top,
                right: left + width,
                bottom: bounds.top + SMALL_BUTTON_HEIGHT,
            };
            let target = Target::Line(RowId::Editor(EditorRow::Pause(index)), place);
            self.draw_row_button(context, palette, cell, RowButton { label, target, kind: ButtonKind::Plain, disabled: false })?;
            left = cell.right + 8.0;
        }
        Ok(())
    }

    /// The running line's accent rail at its card's start.
    pub(in crate::ui) fn draw_running_rail(
        &self,
        context: &mut RenderContext<'_>,
        palette: &Palette,
        row: LogicalRect,
    ) -> Result<(), RenderError> {
        let center = ((row.top + row.bottom) / 2.0).round();
        let rail = LogicalRect {
            left: row.left,
            top: center - 8.0,
            right: row.left + 3.0,
            bottom: center + 8.0,
        };
        context.fill_shape(&self.plate(rail, 1.5), Fill::Solid(palette.accent))
    }
}
