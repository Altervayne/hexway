//! A list to pick from: a step's command, action or hive, the apps a new
//! step or an app field can open (those matching what is typed), and the
//! open windows a matcher is filled from. One line each, the chosen one checked; a list with
//! nothing in it says so.

// -- Crate Imports --
use super::model::{AppChoice, DraftKind, EditorModel};
use super::rows::{EditorRow, Field};
use super::values::{keys_of, offered_actions};
use crate::locale::{Catalog, folded_text};
use crate::render::theme::Palette;
use crate::render::{
    Error as RenderError, Fill, LogicalRect, RenderContext, TextAlignment, TextStyle,
};
use crate::ui::copy::{builtin_name, not_added_reason};
use crate::ui::glyphs::glyph_edit;
use crate::ui::settings::SettingsView;
use crate::ui::settings::control_size::LINE_ROW;
use crate::ui::settings::copy;
use crate::ui::settings::rows::RowId;
use crate::ui::settings::target::Target;

/// The most apps a new step's list shows.
const APPS_SHOWN: usize = 8;

/// The installed apps whose name holds `filter`, case and accents aside.
pub(in crate::ui) fn matching_apps<'a>(model: &'a EditorModel, filter: &str) -> Vec<&'a AppChoice> {
    let needle = folded_text(filter.trim());
    if needle.is_empty() {
        return Vec::new();
    }
    model
        .apps
        .iter()
        .filter(|app| folded_text(&app.name).contains(&needle))
        .take(APPS_SHOWN)
        .collect()
}

/// One line of a list: a name, whether it is the one chosen, and what it
/// does in a quieter line after it, when that is said.
pub(in crate::ui) type ChoiceLine = (String, bool, String);

/// A list row's lines.
pub(in crate::ui) fn choice_lines(
    model: &EditorModel,
    id: RowId,
    filter: &str,
    catalog: &Catalog,
) -> Vec<ChoiceLine> {
    match id {
        RowId::Editor(EditorRow::StepField(_, Field::Command)) => command_lines(model, id),
        RowId::Editor(EditorRow::Draft) if model.view.draft == Some(DraftKind::StepCommand) => {
            command_lines(model, id)
        }
        _ => named_lines(model, id, filter, catalog),
    }
}

/// The quick commands a routine can run, each with its line as Start says
/// it.
fn command_lines(model: &EditorModel, id: RowId) -> Vec<ChoiceLine> {
    let chosen = keys_of(model, id).and_then(|keys| keys.value("target")).unwrap_or_default();
    model
        .runnable_commands()
        .into_iter()
        .map(|command| (command.name.clone(), command.section.eq_ignore_ascii_case(chosen), command.line.clone()))
        .collect()
}

/// A list row's lines by name; an action held whose module is not added says
/// so after it.
fn named_lines(
    model: &EditorModel,
    id: RowId,
    filter: &str,
    catalog: &Catalog,
) -> Vec<ChoiceLine> {
    let chosen = |key: &str, value: &str| {
        keys_of(model, id)
            .and_then(|keys| keys.value(key))
            .is_some_and(|held| held.eq_ignore_ascii_case(value))
    };
    let actions = || {
        offered_actions(model, id)
            .into_iter()
            .map(|action| {
                let name = builtin_name(action.token).unwrap_or(action.name);
                (
                    catalog.text(name).to_owned(),
                    chosen("action", action.token),
                    action.not_added.map(|module| not_added_reason(module).render(catalog)).unwrap_or_default(),
                )
            })
            .collect()
    };
    let hives = || {
        model
            .hives
            .iter()
            .map(|hive| {
                (
                    hive.name.clone(),
                    chosen("target", &format!("hive.{}", hive.id)),
                    String::new(),
                )
            })
            .collect()
    };
    match id {
        RowId::Editor(EditorRow::Field(Field::Action) | EditorRow::StepField(_, Field::Action)) => {
            actions()
        }
        RowId::Editor(EditorRow::StepField(_, Field::Hive)) => hives(),
        RowId::Editor(EditorRow::Windows(_)) => model
            .windows
            .iter()
            .map(|window| (format!("{} - {}", window.app_name, window.title), false, String::new()))
            .collect(),
        RowId::Editor(EditorRow::DraftApps) => matching_apps(model, filter)
            .into_iter()
            .map(|app| (app.name.clone(), false, String::new()))
            .collect(),
        RowId::Editor(EditorRow::Apps(_)) => matching_apps(model, filter)
            .into_iter()
            .map(|app| {
                let target = format!("app:{}", app.parsing_name);
                (app.name.clone(), chosen("target", &target), String::new())
            })
            .collect(),
        RowId::Editor(EditorRow::Draft) => {
            match model
                .view
                .draft
                .or(model.view.kind_change.map(DraftKind::Command))
            {
                Some(DraftKind::StepHive) => hives(),
                _ => actions(),
            }
        }
        _ => Vec::new(),
    }
}

/// How many lines a list row draws: one at least, for its empty line.
pub(in crate::ui) fn choice_height(
    model: &EditorModel,
    id: RowId,
    filter: &str,
    catalog: &Catalog,
) -> f32 {
    choice_lines(model, id, filter, catalog).len().max(1) as f32 * LINE_ROW
}

impl SettingsView {
    /// A list row's lines in `bounds`.
    pub(in crate::ui) fn draw_choices(
        &mut self,
        context: &mut RenderContext<'_>,
        palette: &Palette,
        id: RowId,
        bounds: LogicalRect,
    ) -> Result<(), RenderError> {
        let editor = &self.model.editor;
        let lines = choice_lines(editor, id, &editor.view.filter, self.catalog);
        if let RowId::Editor(EditorRow::Apps(_) | EditorRow::DraftApps) = id {
            let apps = matching_apps(editor, &editor.view.filter);
            self.listed_apps = Some(apps.iter().map(|app| app.parsing_name.clone()).collect());
        }
        let empty = match id {
            RowId::Editor(EditorRow::Windows(_)) => copy::NO_WINDOWS,
            _ => copy::NO_CHOICES,
        };
        self.draw_choice_lines(context, palette, (id, bounds), &lines, empty)
    }

    /// `lines` of the list of row `id` in `bounds`, or `empty` said when it
    /// has none.
    pub(in crate::ui) fn draw_choice_lines(
        &mut self,
        context: &mut RenderContext<'_>,
        palette: &Palette,
        (id, bounds): (RowId, LogicalRect),
        lines: &[ChoiceLine],
        empty: crate::locale::TextKey,
    ) -> Result<(), RenderError> {
        if lines.is_empty() {
            let line = LogicalRect {
                bottom: bounds.top + LINE_ROW,
                ..bounds
            };
            return context.draw_text(
                self.catalog.text(empty),
                TextStyle::Caption,
                line,
                palette.text_tertiary,
                TextAlignment::Leading,
            );
        }
        for (index, (name, chosen, said)) in lines.iter().enumerate() {
            let top = bounds.top + index as f32 * LINE_ROW;
            let line = LogicalRect {
                top,
                bottom: top + LINE_ROW,
                ..bounds
            };
            let target = Target::Choice(id, index);
            if self.hover == Some(target) || self.shows_focus(target) {
                let plate = LogicalRect {
                    top: line.top + 2.0,
                    bottom: line.bottom - 2.0,
                    ..line
                };
                context.fill_shape(&self.plate(plate, 6.0), Fill::Solid(palette.plate_hover))?;
            }
            let center = (line.top + line.bottom) / 2.0;
            if *chosen {
                let check = LogicalRect {
                    left: line.left + 8.0,
                    top: center - 7.0,
                    right: line.left + 22.0,
                    bottom: center + 7.0,
                };
                context.stroke_glyph(&glyph_edit::CHECK, check, palette.accent, self.finish())?;
            }
            let text = LogicalRect {
                left: line.left + 30.0,
                right: line.right - 8.0,
                ..line
            };
            let ink = if *chosen {
                palette.text_primary
            } else {
                palette.text_secondary
            };
            context.draw_text(name, TextStyle::Body, text, ink, TextAlignment::Leading)?;
            if !said.is_empty() {
                let after = text.left + context.measure_text(name, TextStyle::Body).width.ceil() + 12.0;
                let quiet = LogicalRect { left: after.min(text.right), ..text };
                context.draw_text(said, TextStyle::Caption, quiet, palette.text_tertiary, TextAlignment::Leading)?;
            }
            self.hits.push((line, target));
        }
        Ok(())
    }
}
