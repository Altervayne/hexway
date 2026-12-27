//! Where the window is and the way back: the title bar's Back at its far left,
//! always in its place and drawn disabled at the start of history, and the
//! header pinned over the content that names the page shown ("Bar > Quick
//! settings", the parent a link), a module's after its logo, or the search,
//! with a hairline under it while the content is scrolled. When both names do
//! not fit the column, the parent's goes: the rail and Back still say it.

// -- Crate Imports --
use super::SettingsView;
use super::copy;
use super::target::Target;
use crate::render::theme::Palette;
use crate::render::{Error as RenderError, Fill, LogicalRect, RenderContext, TextAlignment, TextStyle};
use crate::ui::ModuleLogo;
use crate::ui::controls::draw_focus_ring;
use crate::ui::glyphs::{draw_module_logo, glyph_edit};

/// The Back cell across the title bar's left end, and its plate.
pub(in crate::ui) const BACK_CELL_WIDTH: f32 = 44.0;
const BACK_PLATE: LogicalRect = LogicalRect {
    left: 4.0,
    top: 4.0,
    right: 40.0,
    bottom: 36.0,
};
/// The parent's plate around its name, and the room the chevron keeps with
/// its gaps.
const CRUMB_PAD: f32 = 6.0;
const CHEVRON_ROOM: f32 = 8.0 + 12.0 + 8.0;
/// A module's logo before its page's name, and the gap after it.
const LOGO_SIDE: f32 = 24.0;
const LOGO_GAP: f32 = 8.0;

impl SettingsView {
    /// The title bar's Back, answering nothing at the start of history.
    pub(in crate::ui) fn draw_back_cell(
        &mut self,
        context: &mut RenderContext<'_>,
        palette: &Palette,
    ) -> Result<(), RenderError> {
        let enabled = self.can_go_back();
        let target = Target::Back;
        let hovered = enabled && self.hover == Some(target);
        let pressed = enabled && self.pressed == Some(target);
        if hovered || pressed {
            let fill = if pressed { palette.surface_pressed } else { palette.surface_control };
            context.fill_shape(&self.plate(BACK_PLATE, 4.0), Fill::Solid(fill))?;
        }
        let ink = match (enabled, self.active) {
            (false, _) => palette.text_disabled,
            _ if hovered || pressed => palette.text_primary,
            (true, true) => palette.text_secondary,
            (true, false) => palette.text_tertiary,
        };
        let glyph = LogicalRect {
            left: 16.0,
            top: 14.0,
            right: 28.0,
            bottom: 26.0,
        };
        context.stroke_glyph(&glyph_edit::CHEVRON_LEFT, glyph, ink, self.finish())?;
        if enabled && self.shows_focus(target) {
            draw_focus_ring(context, palette, self.style, BACK_PLATE, 4.0)?;
        }
        // The cell answers in both states, so it never drags the window.
        let cell = LogicalRect {
            left: 0.0,
            top: 0.0,
            right: BACK_CELL_WIDTH,
            bottom: BACK_PLATE.bottom + 4.0,
        };
        self.hits.push((cell, target));
        Ok(())
    }

    /// The header over the content: the page's name after its parent's, or
    /// the search's.
    pub(in crate::ui) fn draw_header(
        &mut self,
        context: &mut RenderContext<'_>,
        palette: &Palette,
    ) -> Result<(), RenderError> {
        let regions = self.regions();
        let header = regions.header;
        context.fill_rect(header, palette.surface_base)?;
        let line = LogicalRect {
            left: regions.column_left,
            top: header.top + 14.0,
            right: regions.column_left + regions.column_width,
            bottom: header.top + 42.0,
        };
        let catalog = self.catalog;
        let searching = !self.search.text().trim().is_empty();
        let current = match searching {
            true => catalog.text(copy::SEARCH_TITLE),
            false => catalog.text(self.page.name()),
        };
        let measure = |text: &str| context.measure_text(text, TextStyle::Heading).width.ceil();
        let parent = self.page.parent().filter(|_| !searching).map(|parent| (parent, catalog.text(parent.name())));
        let logo = self.page.module().filter(|_| !searching);
        let logo_room = logo.map_or(0.0, |_| LOGO_SIDE + LOGO_GAP);
        let parent = parent.filter(|(_, name)| measure(name) + CHEVRON_ROOM + logo_room + measure(current) <= line.width());
        let mut left = line.left;
        if let Some((page, name)) = parent {
            let target = Target::Crumb(page);
            let width = measure(name);
            let plate = LogicalRect {
                left: left - CRUMB_PAD,
                top: line.top - 2.0,
                right: left + width + CRUMB_PAD,
                bottom: line.bottom + 2.0,
            };
            let hovered = self.hover == Some(target) || self.pressed == Some(target);
            if hovered {
                context.fill_shape(&self.plate(plate, 4.0), Fill::Solid(palette.surface_control))?;
            }
            let ink = if hovered { palette.text_primary } else { palette.text_secondary };
            context.draw_text(name, TextStyle::Heading, LogicalRect { left, ..line }, ink, TextAlignment::Leading)?;
            if self.shows_focus(target) {
                draw_focus_ring(context, palette, self.style, plate, 4.0)?;
            }
            self.hits.push((plate, target));
            let center = (line.top + line.bottom) / 2.0;
            let chevron = LogicalRect {
                left: left + width + 8.0,
                top: center - 6.0,
                right: left + width + 20.0,
                bottom: center + 6.0,
            };
            context.stroke_glyph(&glyph_edit::CHEVRON_RIGHT, chevron, palette.text_tertiary, self.finish())?;
            left += width + CHEVRON_ROOM;
        }
        if let Some(module) = logo {
            let top = (line.top + line.bottom - LOGO_SIDE) / 2.0;
            let mark = LogicalRect { left, top, right: left + LOGO_SIDE, bottom: top + LOGO_SIDE };
            draw_module_logo(context, mark, ModuleLogo::of(module), &palette.logo, 1.0)?;
            left += logo_room;
        }
        let current_box = LogicalRect { left, ..line };
        context.draw_text(current, TextStyle::Heading, current_box, palette.text_primary, TextAlignment::Leading)?;
        if self.scroll > 0.0 {
            let scale = context.dpi_scale();
            let lid = LogicalRect {
                top: scale.snap(header.bottom) - scale.device_pixel(),
                bottom: scale.snap(header.bottom),
                ..header
            };
            context.fill_rect(lid, palette.stroke_subtle)?;
        }
        Ok(())
    }
}
