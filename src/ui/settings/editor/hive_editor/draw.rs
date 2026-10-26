//! The hive editor's controls, drawn: the hive's name field, its colours as
//! hexagons (the chosen one ringed), its mark with Icon..., a member's
//! Rename, Make lead and Remove, and its name field in place of its label
//! while open, "+ Add an open window" and the windows it lists, the
//! routine that reopens closed windows with Choose... and its list, and the
//! arrangement, which `map_draw` draws.

// -- Crate Imports --
use super::super::super::SettingsView;
use super::super::super::copy;
use super::super::super::layout::RowLayout;
use super::super::super::model::SettingsModel;
use super::super::super::row_controls::RowButton;
use super::super::super::rows::RowId;
use super::super::super::target::Target;
use super::super::draw_choices::ChoiceLine;
use super::super::model::{HiveListing, WindowChoice};
use super::hive_input::RENAME;
use super::open_hive;
use crate::render::theme::{OBJECT_COLOURS, Palette, object_colour};
use crate::render::{
    Error as RenderError, Fill, LogicalRect, RenderContext, Shape, ShapeAxis, TextAlignment,
    TextStyle,
};
use crate::ui::HiveFace;
use crate::ui::bar::draw_hive_mark;
use crate::ui::controls::{
    BUTTON_HEIGHT, ButtonKind, FIELD_HEIGHT, FieldLook, button_width, draw_text_field,
};
use crate::ui::settings::control_size::LINE_ROW;

/// The name field's width.
pub(super) const NAME_WIDTH: f32 = 240.0;
/// The arrangement map's height.
pub(super) const MAP_HEIGHT: f32 = 208.0;
/// A colour swatch and the gap between two.
const SWATCH_WIDTH: f32 = 28.0;
const SWATCH_HEIGHT: f32 = 24.0;
const SWATCH_GAP: f32 = 8.0;

/// The hive's plate beside Icon..., as the bar draws it.
pub(super) const PLATE_WIDTH: f32 = 26.0;

/// A list of `count` lines' height: one line at least, for its empty line.
pub(super) fn list_height(count: usize) -> f32 {
    count.max(1) as f32 * LINE_ROW
}

/// The windows open now that are not in the open hive.
pub(super) fn addable_windows(model: &SettingsModel) -> Vec<&WindowChoice> {
    let held: Vec<isize> = open_hive(model)
        .map(|hive| hive.members.iter().filter_map(|member| member.window).collect())
        .unwrap_or_default();
    model.editor.windows.iter().filter(|window| !held.contains(&window.window)).collect()
}

/// The name of the routine that reopens the open hive's closed windows, or
/// None.
pub(super) fn reopens_name(model: &SettingsModel, catalog: &crate::locale::Catalog) -> String {
    let rebuild = open_hive(model).and_then(|hive| hive.rebuild.as_deref());
    rebuild
        .and_then(|section| model.editor.routines.iter().find(|routine| routine.section == section))
        .map_or_else(|| catalog.text(copy::REOPENS_NONE).to_owned(), |routine| routine.name.clone())
}

/// The routines a hive can reopen its closed windows with, after None: by
/// section, each with its line.
pub(in crate::ui) fn reopen_choices(model: &SettingsModel) -> Vec<(Option<String>, String, String)> {
    let routines = model.editor.routines.iter();
    let named = routines.map(|routine| (Some(routine.section.clone()), routine.name.clone(), routine.line.clone()));
    std::iter::once((None, String::new(), String::new())).chain(named).collect()
}

/// The colours a hive can take: Hexway's by name, then the person's own.
pub(super) fn colour_choices(model: &SettingsModel) -> Vec<String> {
    OBJECT_COLOURS
        .iter()
        .map(|(name, _)| (*name).to_owned())
        .chain(model.settings.look.object_colors.iter().map(|colour| colour.canonical_text()))
        .collect()
}

fn per_line(room: f32) -> usize {
    (((room + SWATCH_GAP) / (SWATCH_WIDTH + SWATCH_GAP)).floor() as usize).max(1)
}

/// The colour row's height in `room`.
pub(super) fn swatches_height(model: &SettingsModel, room: f32) -> f32 {
    let lines = colour_choices(model).len().div_ceil(per_line(room));
    lines as f32 * (SWATCH_HEIGHT + SWATCH_GAP) - SWATCH_GAP
}

impl SettingsView {
    /// Draw `row`'s control when it is one of the hive editor's; returns
    /// whether it was.
    pub(in crate::ui) fn draw_hive_control(
        &mut self,
        context: &mut RenderContext<'_>,
        palette: &Palette,
        row: &RowLayout,
        bounds: LogicalRect,
    ) -> Result<bool, RenderError> {
        match row.spec.id {
            RowId::HiveName => self.draw_hive_name(context, palette, bounds)?,
            RowId::HiveIcon => {
                let face = open_hive(&self.model).map(|hive| HiveFace {
                    monogram: hive.monogram.clone(),
                    glyph: hive.glyph.clone(),
                    color: hive.colour.clone(),
                    segments: Vec::new(),
                    count: None,
                    changed: false,
                });
                if let Some(face) = face {
                    let center = (bounds.left + PLATE_WIDTH / 2.0, (bounds.top + bounds.bottom) / 2.0);
                    draw_hive_mark(context, palette, (center, (PLATE_WIDTH, 21.0)), &face)?;
                }
                let at = (bounds.left + PLATE_WIDTH + 12.0, bounds.top);
                self.draw_hive_button(context, palette, at, (copy::HIVE_ICON_BUTTON, Target::Button(row.spec.id), ButtonKind::Plain))?;
            }
            RowId::HiveAddWindow => {
                let listing = self.model.editor.view.listing == Some(HiveListing::AddWindow);
                let kind = if listing { ButtonKind::Accent } else { ButtonKind::Plain };
                let at = (bounds.left, bounds.top - (FIELD_HEIGHT - BUTTON_HEIGHT) / 2.0);
                self.draw_hive_button(context, palette, at, (copy::ADD_OPEN_WINDOW, Target::Button(row.spec.id), kind))?;
            }
            RowId::HiveWindows => {
                let lines: Vec<ChoiceLine> = addable_windows(&self.model)
                    .iter()
                    .map(|window| (format!("{} - {}", window.app_name, window.title), false, String::new()))
                    .collect();
                self.draw_choice_lines(context, palette, (row.spec.id, bounds), &lines, copy::NO_WINDOWS)?;
            }
            RowId::HiveReopens => {
                let name = reopens_name(&self.model, self.catalog);
                let width = context.measure_text(&name, TextStyle::Body).width.ceil();
                let words = LogicalRect { right: bounds.left + width, ..bounds };
                context.draw_text(&name, TextStyle::Body, words, palette.text_primary, TextAlignment::Leading)?;
                let listing = self.model.editor.view.listing == Some(HiveListing::Reopens);
                let kind = if listing { ButtonKind::Accent } else { ButtonKind::Plain };
                let at = (words.right + 12.0, bounds.top);
                self.draw_hive_button(context, palette, at, (copy::CHOOSE_BUTTON, Target::Button(row.spec.id), kind))?;
            }
            RowId::HiveReopensList => {
                let chosen = open_hive(&self.model).and_then(|hive| hive.rebuild.clone());
                let none = self.catalog.text(copy::REOPENS_NONE).to_owned();
                let lines: Vec<ChoiceLine> = reopen_choices(&self.model)
                    .into_iter()
                    .map(|(routine, name, line)| {
                        let marked = routine == chosen;
                        (if routine.is_none() { none.clone() } else { name }, marked, line)
                    })
                    .collect();
                self.draw_choice_lines(context, palette, (row.spec.id, bounds), &lines, copy::NO_CHOICES)?;
            }
            RowId::HiveColour => self.draw_hive_colours(context, palette, bounds)?,
            RowId::HiveMember(index) => {
                let lead = open_hive(&self.model)
                    .and_then(|hive| hive.members.get(index))
                    .is_some_and(|member| member.lead);
                // Take out keeps its place at the right on every row; the
                // lead has no Make it lead before it, and Rename comes first.
                let remove = button_width(context, self.catalog.text(copy::REMOVE_MEMBER_BUTTON), false);
                let make = button_width(context, self.catalog.text(copy::MAKE_LEAD_BUTTON), false);
                let rename = button_width(context, self.catalog.text(copy::RENAME_MEMBER_BUTTON), false);
                let remove_left = bounds.right - remove;
                let make_left = if lead { remove_left } else { remove_left - 8.0 - make };
                let target = Target::Line(row.spec.id, RENAME);
                let at = (make_left - 8.0 - rename, bounds.top);
                self.draw_hive_button(context, palette, at, (copy::RENAME_MEMBER_BUTTON, target, ButtonKind::Plain))?;
                if !lead {
                    let target = Target::Line(row.spec.id, 0);
                    let at = (make_left, bounds.top);
                    self.draw_hive_button(context, palette, at, (copy::MAKE_LEAD_BUTTON, target, ButtonKind::Plain))?;
                }
                let target = Target::Line(row.spec.id, 1);
                let at = (remove_left, bounds.top);
                self.draw_hive_button(context, palette, at, (copy::REMOVE_MEMBER_BUTTON, target, ButtonKind::Critical))?;
            }
            RowId::HiveArrangement => self.draw_hive_map(context, palette, bounds)?,
            _ => return Ok(false),
        }
        Ok(true)
    }

    /// A button at `at`, returning where the next one may start.
    fn draw_hive_button(
        &mut self,
        context: &mut RenderContext<'_>,
        palette: &Palette,
        (left, top): (f32, f32),
        (label, target, kind): (crate::locale::TextKey, Target, ButtonKind),
    ) -> Result<f32, RenderError> {
        let label = self.catalog.text(label);
        let width = button_width(context, label, false);
        let top = top + (FIELD_HEIGHT - BUTTON_HEIGHT) / 2.0;
        let button = LogicalRect {
            left,
            top,
            right: left + width,
            bottom: top + BUTTON_HEIGHT,
        };
        self.draw_row_button(
            context,
            palette,
            button,
            RowButton {
                label,
                target,
                kind,
                disabled: false,
            },
        )?;
        Ok(button.right + 8.0)
    }

    fn draw_hive_name(
        &mut self,
        context: &mut RenderContext<'_>,
        palette: &Palette,
        bounds: LogicalRect,
    ) -> Result<(), RenderError> {
        let id = RowId::HiveName;
        let field = LogicalRect {
            right: (bounds.left + NAME_WIDTH).min(bounds.right),
            bottom: bounds.top + FIELD_HEIGHT,
            ..bounds
        };
        let editing = self
            .field
            .as_ref()
            .filter(|field| field.row == Some(id))
            .map(|field| &field.edit);
        let name = open_hive(&self.model).map(|hive| hive.name.clone()).unwrap_or_default();
        let look = FieldLook {
            text: &name,
            placeholder: "",
            editing,
            refused: false,
            disabled: false,
            lead: 0.0,
            scroll: self.text_pointer.scroll(),
        };
        let caret = draw_text_field(context, palette, self.style, field, &look)?;
        if editing.is_some() {
            self.caret = caret;
        }
        self.field_hit(context, palette, field, id, false)
    }

    fn draw_hive_colours(
        &mut self,
        context: &mut RenderContext<'_>,
        palette: &Palette,
        bounds: LogicalRect,
    ) -> Result<(), RenderError> {
        let chosen = open_hive(&self.model).and_then(|hive| hive.colour.clone());
        let per_line = per_line(bounds.width());
        for (index, name) in colour_choices(&self.model).iter().enumerate() {
            let Some(fill) = object_colour(name) else {
                continue;
            };
            let left = bounds.left + (index % per_line) as f32 * (SWATCH_WIDTH + SWATCH_GAP);
            let top = bounds.top + (index / per_line) as f32 * (SWATCH_HEIGHT + SWATCH_GAP);
            let cell = LogicalRect {
                left,
                top,
                right: left + SWATCH_WIDTH,
                bottom: top + SWATCH_HEIGHT,
            };
            let hexagon = |cell: LogicalRect| Shape::Hexagon {
                bounds: cell,
                point_depth: 7.0,
                axis: ShapeAxis::Horizontal,
            };
            context.fill_shape(&hexagon(cell), Fill::Solid(fill))?;
            let target = Target::Line(RowId::HiveColour, index);
            let ringed = chosen.as_deref().is_some_and(|chosen| chosen.eq_ignore_ascii_case(name));
            if ringed || self.hover == Some(target) {
                let ring = LogicalRect {
                    left: cell.left - 2.0,
                    top: cell.top - 2.0,
                    right: cell.right + 2.0,
                    bottom: cell.bottom + 2.0,
                };
                let colour = if ringed { palette.accent } else { palette.stroke_strong };
                context.stroke_shape(&hexagon(ring), 2.0, colour)?;
            }
            self.hits.push((cell, target));
        }
        Ok(())
    }
}
