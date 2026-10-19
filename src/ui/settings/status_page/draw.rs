//! Drawing the status rows' lines: each calendar file by its name with its
//! state and age under it, and Choose file... and Remove, then Add file...
//! while a slot is free; each world clock by its place with its zone, and
//! Remove; the field that adds a place; and "On the bar"'s modules, each
//! with its checkbox and Move up and Move down. A slot `config.ini` sets
//! says so in place of its buttons.

// -- Crate Imports --
use super::super::SettingsView;
use super::super::copy;
use super::super::layout::RowLayout;
use super::super::row_controls::RowButton;
use super::super::rows::{Control, RowId};
use super::super::target::Target;
use super::LINE;
use crate::config::SettingKey;
use crate::render::theme::Palette;
use crate::render::{Error as RenderError, LogicalRect, RenderContext, TextAlignment, TextStyle};
use crate::ui::AgendaFileState;
use crate::ui::controls::{ButtonKind, FieldLook, button_width, draw_text_field};
use crate::ui::copy::world_clock_name;

/// A day this many days old says the file is stale.
const STALE_DAYS: i64 = 7;
/// The place field's widest.
const FIELD_WIDTH: f32 = 280.0;

/// A line's action, by its place in the line.
pub(super) fn line_target(id: RowId, line: usize, action: usize) -> Target {
    Target::Line(id, line * 4 + action)
}

impl SettingsView {
    /// Draw a status row's control; returns whether `row` is one.
    pub(in crate::ui) fn draw_status_control(
        &mut self,
        context: &mut RenderContext<'_>,
        palette: &Palette,
        row: &RowLayout,
        bounds: LogicalRect,
    ) -> Result<bool, RenderError> {
        if row.spec.control != Control::Status {
            return Ok(false);
        }
        let disabled = row.text.disabled();
        match row.spec.id {
            RowId::CalendarFiles => self.draw_calendar_files(context, palette, bounds)?,
            RowId::WorldClocks => self.draw_world_clocks(context, palette, bounds)?,
            RowId::WorldPlace => self.draw_place_field(context, palette, bounds, disabled)?,
            RowId::WorldCities => self.draw_world_cities(context, palette, bounds, disabled)?,
            RowId::OnTheBar => self.draw_on_the_bar(context, palette, bounds, disabled)?,
            RowId::HiddenPlayers => self.draw_hidden_players(context, palette, bounds, disabled)?,
            RowId::TrayIcons => self.draw_tray_icons(context, palette, bounds, disabled)?,
            _ => {}
        }
        Ok(true)
    }

    /// One line's name and the caption under it, left of `right`.
    pub(super) fn draw_named_line(
        &mut self,
        context: &mut RenderContext<'_>,
        palette: &Palette,
        line: LogicalRect,
        (name, caption, alarm): (&str, &str, bool),
    ) -> Result<(), RenderError> {
        let name_box = LogicalRect {
            top: line.top + 4.0,
            bottom: line.top + 24.0,
            ..line
        };
        context.draw_text(name, TextStyle::Body, name_box, palette.text_primary, TextAlignment::Leading)?;
        let caption_box = LogicalRect {
            top: line.top + 24.0,
            bottom: line.top + 40.0,
            ..line
        };
        let colour = if alarm { palette.text_primary } else { palette.text_tertiary };
        context.draw_text(caption, TextStyle::Caption, caption_box, colour, TextAlignment::Leading)
    }

    /// Buttons right-aligned at the end of `line`, last first; returns where
    /// the words before them must end.
    pub(super) fn draw_line_buttons(
        &mut self,
        context: &mut RenderContext<'_>,
        palette: &Palette,
        line: LogicalRect,
        buttons: &[(&str, Target, bool)],
    ) -> Result<f32, RenderError> {
        let mut right = line.right;
        for (label, target, disabled) in buttons.iter().rev() {
            let width = button_width(context, label, true);
            let middle = (line.top + line.bottom) / 2.0;
            let bounds = LogicalRect {
                left: right - width,
                top: middle - 12.0,
                right,
                bottom: middle + 12.0,
            };
            let button = RowButton {
                label,
                target: *target,
                kind: ButtonKind::Plain,
                disabled: *disabled,
            };
            self.draw_row_button(context, palette, bounds, button)?;
            right = bounds.left - 8.0;
        }
        Ok(right - 4.0)
    }

    pub(super) fn line_at(bounds: LogicalRect, index: usize) -> LogicalRect {
        let top = bounds.top + index as f32 * LINE;
        LogicalRect {
            top,
            bottom: top + LINE,
            ..bounds
        }
    }

    fn draw_calendar_files(
        &mut self,
        context: &mut RenderContext<'_>,
        palette: &Palette,
        bounds: LogicalRect,
    ) -> Result<(), RenderError> {
        let catalog = self.catalog;
        let files = self.model.calendar.files.clone();
        let today = self.model.calendar.today;
        for (index, file) in files.iter().enumerate() {
            let line = Self::line_at(bounds, index);
            let lock = self.model.settings.lock(SettingKey::CalendarFile(file.slot as u8)).map(|lock| lock.text());
            let age = file.updated.zip(today).map(|(updated, today)| today.day_number() - updated.day_number());
            let date = file.updated.map(|day| crate::ui::status::short_date(catalog, day)).unwrap_or_default();
            let (caption, alarm) = match (&lock, file.same_as, file.own_folder, file.state) {
                (Some(lock), ..) => (catalog.fill(copy::SET_IN_CONFIG_BY_LINE, [lock]), false),
                (None, Some(earlier), ..) => (catalog.fill(copy::FILE_SAME_AS, [&(earlier + 1).to_string()]), true),
                (None, None, true, _) => (catalog.text(copy::FILE_OWN_FOLDER).to_owned(), true),
                _ if file.not_local => (catalog.text(copy::FILE_NOT_LOCAL).to_owned(), true),
                (None, None, false, AgendaFileState::InUse) => (catalog.text(copy::FILE_IN_USE).to_owned(), true),
                (None, None, false, AgendaFileState::Missing) => (catalog.text(copy::FILE_MISSING).to_owned(), true),
                (None, None, false, AgendaFileState::Unreadable) => (catalog.text(copy::FILE_UNREADABLE).to_owned(), true),
                (None, None, false, AgendaFileState::Reading) => (catalog.text(copy::FILE_NOT_READ).to_owned(), false),
                _ if age.is_some_and(|age| age > STALE_DAYS) || file.state == AgendaFileState::Stale => {
                    (catalog.fill(copy::FILE_STALE, [&date]), true)
                }
                _ if file.updated.is_some() => (catalog.fill(copy::FILE_UPDATED, [&date]), false),
                _ => (String::new(), false),
            };
            let caption = match file.left_out {
                0 => caption,
                left_out => {
                    let skipped = catalog.count(copy::FILE_LEFT_OUT, left_out as usize, []);
                    catalog.fill(copy::CAPTION_NOTES, [&caption, &skipped])
                }
            };
            let words_right = if lock.is_some() {
                line.right
            } else {
                let buttons = [
                    (catalog.text(copy::CHOOSE_FILE), line_target(RowId::CalendarFiles, index, 0), false),
                    (catalog.text(copy::REMOVE_FILE), line_target(RowId::CalendarFiles, index, 1), false),
                ];
                self.draw_line_buttons(context, palette, line, &buttons)?
            };
            let words = LogicalRect {
                right: words_right,
                ..line
            };
            self.draw_named_line(context, palette, words, (&file.name, &caption, alarm))?;
        }
        let free = self.free_calendar_slot().is_some();
        let next = Self::line_at(bounds, files.len());
        if free {
            let label = catalog.text(copy::ADD_FILE);
            let target = line_target(RowId::CalendarFiles, files.len(), 2);
            let width = button_width(context, label, false);
            let middle = (next.top + next.bottom) / 2.0;
            let button = LogicalRect {
                left: next.left,
                top: middle - 14.0,
                right: next.left + width,
                bottom: middle + 14.0,
            };
            let row_button = RowButton {
                label,
                target,
                kind: ButtonKind::Plain,
                disabled: false,
            };
            self.draw_row_button(context, palette, button, row_button)?;
        } else if files.is_empty() {
            context.draw_text(catalog.text(copy::NO_FILES), TextStyle::Caption, next, palette.text_tertiary, TextAlignment::Leading)?;
        }
        Ok(())
    }

    fn draw_world_clocks(
        &mut self,
        context: &mut RenderContext<'_>,
        palette: &Palette,
        bounds: LogicalRect,
    ) -> Result<(), RenderError> {
        let catalog = self.catalog;
        let clocks: Vec<(usize, crate::config::WorldClock)> = self
            .model
            .settings
            .world_clocks
            .iter()
            .enumerate()
            .filter_map(|(slot, clock)| Some((slot, clock.clone()?)))
            .collect();
        if clocks.is_empty() {
            let line = Self::line_at(bounds, 0);
            return context.draw_text(catalog.text(copy::NO_WORLD_CLOCKS), TextStyle::Caption, line, palette.text_tertiary, TextAlignment::Leading);
        }
        for (index, (slot, clock)) in clocks.iter().enumerate() {
            let line = Self::line_at(bounds, index);
            let lock = self.model.settings.lock(SettingKey::WorldZone(*slot as u8)).map(|lock| lock.text());
            let known = self.model.calendar.zones_known.get(*slot).copied().unwrap_or(true);
            let name = world_clock_name(clock.label.as_deref(), &clock.zone, catalog);
            let (caption, alarm) = match (&lock, known) {
                (Some(lock), _) => (catalog.fill(copy::SET_IN_CONFIG_BY_LINE, [lock]), false),
                (None, false) => (catalog.text(copy::WORLD_UNKNOWN_ZONE).to_owned(), true),
                (None, true) => (clock.zone.clone(), false),
            };
            let words_right = if lock.is_some() {
                line.right
            } else {
                let remove = [(catalog.text(copy::REMOVE_FILE), line_target(RowId::WorldClocks, index, 1), false)];
                self.draw_line_buttons(context, palette, line, &remove)?
            };
            let words = LogicalRect {
                right: words_right,
                ..line
            };
            self.draw_named_line(context, palette, words, (&name, &caption, alarm))?;
        }
        Ok(())
    }

    fn draw_place_field(
        &mut self,
        context: &mut RenderContext<'_>,
        palette: &Palette,
        bounds: LogicalRect,
        disabled: bool,
    ) -> Result<(), RenderError> {
        let id = RowId::WorldPlace;
        let full = self.free_world_slot().is_none();
        let disabled = disabled || full;
        let editing = self.field.as_ref().filter(|field| field.row == Some(id)).map(|field| &field.edit);
        let placeholder = if full {
            self.catalog.text(copy::WORLD_FULL)
        } else {
            self.catalog.text(copy::WORLD_PLACEHOLDER)
        };
        let field = LogicalRect {
            right: bounds.left + FIELD_WIDTH.min(bounds.width()),
            ..bounds
        };
        let look = FieldLook {
            text: "",
            placeholder,
            editing,
            refused: self.note.as_ref().is_some_and(|(row, _)| *row == id),
            disabled,
            lead: 0.0,
            scroll: self.text_pointer.scroll(),
        };
        let caret = draw_text_field(context, palette, self.style, field, &look)?;
        if editing.is_some() {
            self.caret = caret;
        }
        self.field_hit(context, palette, field, id, disabled)
    }
}
