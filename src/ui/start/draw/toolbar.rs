//! Edit mode's toolbar, in the page header's row: the page's name as a
//! button (or its name field), "Saved" or the failure with Retry, "+ Page",
//! Undo and Redo (dimmed with nothing to walk), "..." and Done, the one orange
//! object while editing.

// -- Crate Imports --
use super::header::{Edge, GAP, HeaderButton};
use crate::render::theme::Palette;
use crate::render::{
    Error as RenderError, Fill, LogicalRect, RenderContext, TextAlignment, TextStyle,
};
use crate::ui::glyphs::glyph_edit;
use crate::ui::start::edit::NameSubject;
use crate::ui::start::geometry::StartGeometry;
use crate::ui::start::start_copy::{ADD_PAGE, DONE, NOT_SAVED, PAGE_NUMBER, RETRY, SAVED};
use crate::ui::start::{Start, Target};

impl Start {
    pub(super) fn draw_toolbar(
        &mut self,
        context: &mut RenderContext<'_>,
        palette: &Palette,
        geometry: StartGeometry,
    ) -> Result<(), RenderError> {
        let row = self.header_row(geometry);
        let done_label = self.styled(self.text(DONE));
        let done_width = (context
            .measure_text(&done_label, TextStyle::CaptionStrong)
            .width
            + 24.0)
            .ceil();
        let done = self.button_box(row.right, done_width);
        let done_fill = if self.pressed == Some(Target::Done) {
            palette.accent_pressed
        } else {
            palette.accent
        };
        context.fill_shape(&self.plate_shape(done, 6.0), Fill::Solid(done_fill))?;
        context.draw_text(
            &done_label,
            TextStyle::CaptionStrong,
            done,
            palette.on_accent,
            TextAlignment::Center,
        )?;
        self.hits.push((done, Target::Done));
        let more = self.icon_button(
            context,
            palette,
            done.left - GAP,
            &glyph_edit::MORE,
            Target::More,
            true,
        )?;
        let redo = self.icon_button(
            context,
            palette,
            more.left - GAP,
            &glyph_edit::REDO,
            Target::Redo,
            self.arrange.can_redo,
        )?;
        let undo = self.icon_button(
            context,
            palette,
            redo.left - GAP,
            &glyph_edit::UNDO,
            Target::Undo,
            self.arrange.can_undo,
        )?;
        let add_page = HeaderButton {
            edge: Edge::Right(undo.left - GAP),
            label: self.text(ADD_PAGE),
            glyph: Some((&glyph_edit::PLUS, true)),
            target: Target::AddPage,
        };
        let add_page = self.header_button(context, palette, add_page)?;
        let status_right = add_page.left - 8.0;

        // The page's name, a button that renames it.
        let renaming = matches!(&self.arrange.name, Some(field) if matches!(field.subject, NameSubject::Page(_)));
        let name = self
            .layout
            .pages
            .get(self.page)
            .and_then(|page| page.name.clone())
            .unwrap_or_else(|| {
                self.catalog
                    .fill(PAGE_NUMBER, [&(self.page + 1).to_string()])
            });
        let name = self.styled(&name);
        let name_width = (context.measure_text(&name, TextStyle::Label).width + 16.0 + 10.0 + GAP)
            .ceil()
            .max(80.0);
        let name_box = LogicalRect {
            left: row.left,
            right: row.left + name_width,
            ..self.button_box(row.left + name_width, name_width)
        };
        if renaming {
            let field_box = LogicalRect {
                right: (row.left + 200.0).min(status_right),
                ..name_box
            };
            self.draw_field_in(context, palette, field_box)?;
            self.hits.push((field_box, Target::NameField));
        } else {
            self.control_plate(
                context,
                palette,
                Target::PageName,
                name_box,
                Some(palette.surface_control),
                false,
            )?;
            let text_box = LogicalRect {
                left: name_box.left + 8.0,
                right: name_box.right - 8.0 - 10.0 - GAP,
                ..name_box
            };
            context.draw_text(
                &name,
                TextStyle::Label,
                text_box,
                self.plate_palette(palette, true).text_secondary,
                TextAlignment::Leading,
            )?;
            let middle = (name_box.top + name_box.bottom) / 2.0;
            let pencil = LogicalRect {
                left: name_box.right - 18.0,
                top: middle - 5.0,
                right: name_box.right - 8.0,
                bottom: middle + 5.0,
            };
            context.stroke_glyph(
                &glyph_edit::PENCIL,
                pencil,
                palette.text_secondary,
                self.finish(),
            )?;
            self.hits.push((name_box, Target::PageName));
        }

        // "Saved", or the failure.
        let status_box = LogicalRect {
            left: name_box.right + 12.0,
            right: status_right,
            ..row
        };
        if self.arrange.save_failed {
            let retry_label = self.styled(self.text(RETRY));
            let retry_width = (context
                .measure_text(&retry_label, TextStyle::CaptionStrong)
                .width
                + 16.0)
                .ceil();
            let retry = self.button_box(status_box.right, retry_width);
            let retry_fill = if self.pressed == Some(Target::RetrySave) {
                palette.plate_pressed
            } else {
                palette.surface_control
            };
            context.fill_shape(&self.plate_shape(retry, 6.0), Fill::Solid(retry_fill))?;
            context.draw_text(
                &retry_label,
                TextStyle::CaptionStrong,
                retry,
                palette.text_primary,
                TextAlignment::Center,
            )?;
            self.hits.push((retry, Target::RetrySave));
            // The toolbar has room for the word; the footer line says the
            // whole sentence.
            let failure = self.styled(self.text(NOT_SAVED));
            let failure_box = LogicalRect {
                right: retry.left - 8.0,
                ..status_box
            };
            context.draw_text(
                &failure,
                TextStyle::Caption,
                failure_box,
                palette.status_critical,
                TextAlignment::Trailing,
            )?;
        } else if self.arrange.saved_until.is_some() {
            let saved = self.styled(self.text(SAVED));
            context.draw_text(
                &saved,
                TextStyle::Caption,
                status_box,
                palette.text_tertiary,
                TextAlignment::Trailing,
            )?;
        }
        Ok(())
    }
}
