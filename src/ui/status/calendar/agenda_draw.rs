//! Drawing the agenda: the rule, the day line ("Today" or the day selected),
//! then the fixed viewport, which scrolls: the day's rows (each drawn in
//! `event_draw`), then "No events" or "Nothing else today" with the next one.
//! A file being read, or a day past what was read, shows the loading cue; a
//! file that does not read one line and a way to choose another, a file
//! another program holds one line while it is tried again. The foot names
//! the file and its age; with no file set it is the way to add one.

// -- Crate Imports --
use super::draw::shifted;
use super::feed::{AgendaFeed, AgendaFile, AgendaFileState};
use super::geometry::{AgendaGeometry, Geometry, ROW};
use super::words::{
    ADD_FILE, CHOOSE, IN_USE, MISSING, SOURCE, STALE, TODAY, UNREADABLE, day_line, short_date,
};
use super::{CalendarPanel, Target};
use crate::config::BarStyle;
use crate::render::theme::Palette;
use crate::render::{
    Error as RenderError, LogicalPoint, LogicalRect, RenderContext, TextAlignment, TextStyle,
};
use crate::ui::copy::console_upper;
use crate::ui::glyphs::waits_for;

/// The loading cue's key among a window's spinners.
const READING_KEY: u64 = 0x6361_6C65_6E64_6172;
/// An upcoming file older than this many days says it.
const STALE_DAYS: i64 = 7;

impl CalendarPanel {
    /// The file to name when no file reads at all.
    pub(super) fn trouble(&self) -> Option<&AgendaFile> {
        let AgendaFeed::Files { files, .. } = &self.feed.agenda else {
            return None;
        };
        let reads = |file: &&AgendaFile| {
            matches!(file.state, AgendaFileState::Ready | AgendaFileState::Stale | AgendaFileState::Reading)
        };
        (!files.iter().any(|file| reads(&file))).then(|| files.first()).flatten()
    }

    /// Whether "Choose another..." shows under the trouble line: not for a
    /// file only held for now.
    pub(super) fn choose_shown(&self) -> bool {
        self.trouble().is_some_and(|file| file.state != AgendaFileState::InUse)
    }

    fn reading(&self) -> bool {
        let AgendaFeed::Files { files, .. } = &self.feed.agenda else {
            return false;
        };
        let first_read = !files.is_empty() && files.iter().all(|file| file.state == AgendaFileState::Reading);
        first_read || self.day_rows.pending
    }

    /// The line naming a file that does not read.
    fn trouble_line(&self, file: &AgendaFile) -> String {
        let key = match file.state {
            AgendaFileState::Missing => MISSING,
            AgendaFileState::InUse => IN_USE,
            _ => UNREADABLE,
        };
        self.catalog.fill(key, [&file.name])
    }

    pub(super) fn draw_agenda(
        &self,
        context: &mut RenderContext<'_>,
        palette: &Palette,
        geometry: &Geometry,
        origin: LogicalPoint,
    ) -> Result<(), RenderError> {
        let foot = shifted(geometry.foot, origin);
        let Some(agenda) = geometry.agenda else {
            if !self.link_shown() {
                return Ok(());
            }
            return self.draw_link(context, palette, foot, self.catalog.text(ADD_FILE).to_owned());
        };
        let pixel = context.dpi_scale().device_pixel();
        let rule = LogicalRect {
            left: geometry.left + origin.x,
            top: agenda.rule_top + origin.y,
            right: geometry.right + origin.x,
            bottom: agenda.rule_top + origin.y + pixel,
        };
        context.fill_rect(rule, palette.stroke_subtle)?;
        let day = if self.selected == self.feed.now.today {
            self.catalog.text(TODAY).to_owned()
        } else {
            day_line(self.catalog, self.selected)
        };
        let day = match self.style {
            BarStyle::Console => console_upper(&day),
            BarStyle::Premium => day,
        };
        let day_rect = shifted(agenda.day_line, origin);
        context.draw_text(&day, TextStyle::Label, day_rect, palette.text_secondary, TextAlignment::Leading)?;
        let viewport = shifted(agenda.viewport, origin);
        if self.reading() {
            let spinner = LogicalRect {
                left: (viewport.left + viewport.right) / 2.0 - 8.0,
                top: viewport.top + 12.0,
                right: (viewport.left + viewport.right) / 2.0 + 8.0,
                bottom: viewport.top + 28.0,
            };
            waits_for(context, READING_KEY, spinner);
        } else if let Some(file) = self.trouble() {
            let line = LogicalRect {
                bottom: viewport.top + ROW,
                ..viewport
            };
            let text = self.trouble_line(file);
            context.draw_text(&text, TextStyle::Caption, line, palette.text_primary, TextAlignment::Leading)?;
            if self.choose_shown() {
                let second = LogicalRect {
                    top: line.bottom,
                    bottom: line.bottom + ROW,
                    ..line
                };
                self.draw_link(context, palette, second, self.catalog.text(CHOOSE).to_owned())?;
            }
        } else {
            context.with_clip(viewport, |context| self.draw_rows(context, palette, &agenda, origin))?;
        }
        self.draw_foot(context, palette, foot)
    }

    /// A text action: secondary, the accent while hovered.
    fn draw_link(
        &self,
        context: &mut RenderContext<'_>,
        palette: &Palette,
        line: LogicalRect,
        text: String,
    ) -> Result<(), RenderError> {
        let colour = if self.hovered == Some(Target::Link) {
            palette.accent
        } else {
            palette.text_secondary
        };
        context.draw_text(&text, TextStyle::Caption, line, colour, TextAlignment::Leading)?;
        let width = context.measure_text(&text, TextStyle::Caption).width;
        let focus = LogicalRect {
            right: line.left + width,
            top: (line.top + line.bottom) / 2.0 - 9.0,
            bottom: (line.top + line.bottom) / 2.0 + 9.0,
            ..line
        };
        self.draw_focus(context, palette, Target::Link, focus)
    }

    fn draw_rows(
        &self,
        context: &mut RenderContext<'_>,
        palette: &Palette,
        agenda: &AgendaGeometry,
        origin: LogicalPoint,
    ) -> Result<(), RenderError> {
        let viewport = shifted(agenda.viewport, origin);
        let top = viewport.top - self.scroll;
        let line = |offset: f32, height: f32| LogicalRect {
            top: top + offset,
            bottom: top + offset + height,
            ..viewport
        };
        if let Some(text) = self.day_rows.empty_line(self.catalog) {
            let row = LogicalRect {
                left: viewport.left + 14.0,
                ..line(0.0, ROW)
            };
            return context.draw_text(&text, TextStyle::Caption, row, palette.text_tertiary, TextAlignment::Leading);
        }
        let (tops, end) = self.day_rows.tops(self.opened());
        for (index, (offset, height)) in tops.iter().enumerate() {
            let event = &self.day_rows.events[index];
            self.draw_event(context, palette, index, event, line(*offset, *height))?;
        }
        if let Some((closing, next)) = self.day_rows.closing_lines(self.catalog) {
            let first = LogicalRect {
                left: viewport.left + 14.0,
                ..line(end + 12.0, 18.0)
            };
            context.draw_text(&closing, TextStyle::Caption, first, palette.text_tertiary, TextAlignment::Leading)?;
            if let Some(next) = next {
                let second = LogicalRect {
                    left: viewport.left + 14.0,
                    ..line(end + 30.0, 18.0)
                };
                context.draw_text(&next, TextStyle::Caption, second, palette.text_secondary, TextAlignment::Leading)?;
            }
        }
        Ok(())
    }

    /// The foot: the file that most needs saying, by name and age.
    fn draw_foot(
        &self,
        context: &mut RenderContext<'_>,
        palette: &Palette,
        foot: LogicalRect,
    ) -> Result<(), RenderError> {
        let AgendaFeed::Files { files, .. } = &self.feed.agenda else {
            return Ok(());
        };
        if self.trouble().is_some() {
            return Ok(());
        }
        let today = self.feed.now.today.day_number();
        let troubled = files.iter().find(|file| {
            matches!(file.state, AgendaFileState::Missing | AgendaFileState::Unreadable | AgendaFileState::InUse)
        });
        let (text, alarm) = if let Some(file) = troubled {
            (self.trouble_line(file), true)
        } else {
            let oldest = files
                .iter()
                .filter_map(|file| Some((file, file.updated?)))
                .min_by_key(|(_, updated)| updated.day_number());
            let Some((file, updated)) = oldest else {
                return Ok(());
            };
            let date = short_date(self.catalog, updated);
            let stale = today - updated.day_number() > STALE_DAYS || file.state == AgendaFileState::Stale;
            let key = if stale { STALE } else { SOURCE };
            (self.catalog.fill(key, [&file.name, &date]), stale)
        };
        let colour = if alarm { palette.text_primary } else { palette.text_tertiary };
        context.draw_text(&text, TextStyle::Caption, foot, colour, TextAlignment::Leading)
    }
}
