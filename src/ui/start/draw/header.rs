//! The page header's row. On the tiles: the page's name, a corridor
//! hairline, the pencil and the "All apps" button; in edit mode it is the
//! toolbar (`toolbar`); in All apps: "< Pinned", the hairline, the letters
//! button and the count. The header's buttons are drawn here for both.

// -- Crate Imports --
use crate::config::BarStyle;
use crate::render::theme::Palette;
use crate::render::{
    Error as RenderError, Glyph, LogicalRect, RenderContext, TextAlignment, TextStyle,
};
use crate::ui::copy::console_upper;
use crate::ui::glyphs::glyph_edit;
use crate::ui::start::geometry::{CHIP_TOP, HEADER_HEIGHT, HEADER_TOP, SIDE_INSET, StartGeometry};
use crate::ui::start::start_copy::{
    ALL_APPS, APP_COUNT, PAGE_CONSOLE, PAGE_CONSOLE_NAMED, PAGE_NUMBER, PINNED,
};
use crate::ui::start::{Start, Target};

const BUTTON: f32 = 28.0;
pub(super) const GAP: f32 = 6.0;

/// Which edge places a header button.
pub(super) enum Edge {
    Left(f32),
    Right(f32),
}

/// A text button in the header: its place, label, glyph (and whether the
/// glyph leads), and the control it is.
pub(super) struct HeaderButton {
    pub(super) edge: Edge,
    pub(super) label: &'static str,
    pub(super) glyph: Option<(&'static Glyph, bool)>,
    pub(super) target: Target,
}

impl Start {
    /// The header row's top: All apps shows no band, so its header takes the
    /// band's place.
    pub(in crate::ui::start) fn header_top(&self) -> f32 {
        if self.arrange.all_apps.is_some() {
            CHIP_TOP
        } else {
            HEADER_TOP
        }
    }

    pub(super) fn header_row(&self, geometry: StartGeometry) -> LogicalRect {
        LogicalRect {
            left: SIDE_INSET,
            top: self.header_top(),
            right: geometry.panel.right - SIDE_INSET,
            bottom: self.header_top() + HEADER_HEIGHT,
        }
    }

    pub(super) fn button_box(&self, right: f32, width: f32) -> LogicalRect {
        let middle = self.header_top() + HEADER_HEIGHT / 2.0;
        LogicalRect {
            left: right - width,
            top: middle - BUTTON / 2.0,
            right,
            bottom: middle + BUTTON / 2.0,
        }
    }

    /// A text button with an optional glyph before or after its label, placed
    /// by one of its edges. Returns its box.
    pub(super) fn header_button(
        &mut self,
        context: &mut RenderContext<'_>,
        palette: &Palette,
        button: HeaderButton,
    ) -> Result<LogicalRect, RenderError> {
        let HeaderButton {
            edge,
            label,
            glyph,
            target,
        } = button;
        let text = self.styled(label);
        let text_width = context.measure_text(&text, TextStyle::Caption).width;
        let glyph_width = glyph.map_or(0.0, |_| 10.0 + GAP);
        let width = (text_width + glyph_width + 16.0).ceil();
        let right = match edge {
            Edge::Left(left) => left + width,
            Edge::Right(right) => right,
        };
        let bounds = self.button_box(right, width);
        self.control_plate(context, palette, target, bounds, None, false)?;
        let color = if self.hover == Some(target) {
            palette.text_primary
        } else {
            palette.text_secondary
        };
        let mut text_left = bounds.left + 8.0;
        let middle = (bounds.top + bounds.bottom) / 2.0;
        if let Some((glyph, leading)) = glyph {
            let glyph_left = if leading {
                bounds.left + 8.0
            } else {
                bounds.right - 18.0
            };
            let glyph_box = LogicalRect {
                left: glyph_left,
                top: middle - 5.0,
                right: glyph_left + 10.0,
                bottom: middle + 5.0,
            };
            context.stroke_glyph(glyph, glyph_box, color, self.finish())?;
            if leading {
                text_left += 10.0 + GAP;
            }
        }
        let text_bounds = LogicalRect {
            left: text_left,
            right: text_left + text_width + 1.0,
            ..bounds
        };
        context.draw_text(
            &text,
            TextStyle::Caption,
            text_bounds,
            color,
            TextAlignment::Leading,
        )?;
        self.hits.push((bounds, target));
        Ok(bounds)
    }

    /// A square icon button, its right edge at `right`, dimmed when off.
    pub(super) fn icon_button(
        &mut self,
        context: &mut RenderContext<'_>,
        palette: &Palette,
        right: f32,
        glyph: &'static Glyph,
        target: Target,
        enabled: bool,
    ) -> Result<LogicalRect, RenderError> {
        let bounds = self.button_box(right, BUTTON);
        self.control_plate(context, palette, target, bounds, None, false)?;
        let color = if enabled {
            palette.text_secondary
        } else {
            palette
                .text_secondary
                .with_alpha(palette.text_secondary.alpha * 0.4)
        };
        let glyph_box = LogicalRect {
            left: bounds.left + 6.0,
            top: bounds.top + 6.0,
            right: bounds.right - 6.0,
            bottom: bounds.bottom - 6.0,
        };
        context.stroke_glyph(glyph, glyph_box, color, self.finish())?;
        if enabled {
            self.hits.push((bounds, target));
        }
        Ok(bounds)
    }

    /// The corridor hairline across the free part of the row.
    fn header_hairline(
        &self,
        context: &mut RenderContext<'_>,
        palette: &Palette,
        left: f32,
        right: f32,
    ) -> Result<(), RenderError> {
        if right <= left {
            return Ok(());
        }
        let middle = self.header_top() + HEADER_HEIGHT / 2.0;
        let pixel = context.dpi_scale().device_pixel();
        let line = LogicalRect {
            left,
            top: middle,
            right,
            bottom: middle + pixel,
        };
        context.fill_rect(line, palette.stroke_subtle)
    }

    pub(super) fn draw_header(
        &mut self,
        context: &mut RenderContext<'_>,
        palette: &Palette,
        geometry: StartGeometry,
    ) -> Result<(), RenderError> {
        if self.arrange.editing {
            return self.draw_toolbar(context, palette, geometry);
        }
        let row = self.header_row(geometry);
        let page = self.layout.pages.get(self.page);
        let name = page.and_then(|page| page.name.clone());
        let item_count = page.map_or(0, |page| page.items.len());
        let number = (self.page + 1).to_string();
        let padded = format!("{:02}", self.page + 1);
        let label = match (self.style, &name) {
            (BarStyle::Premium, Some(name)) => name.clone(),
            (BarStyle::Premium, None) => self.catalog.fill(PAGE_NUMBER, [&number]),
            (BarStyle::Console, Some(name)) => self
                .catalog
                .fill(PAGE_CONSOLE_NAMED, [&padded, &console_upper(name)]),
            (BarStyle::Console, None) => self.catalog.fill(PAGE_CONSOLE, [&padded]),
        };
        let label_width = context.measure_text(&label, TextStyle::Label).width;
        context.draw_text(
            &label,
            TextStyle::Label,
            row,
            palette.text_secondary,
            TextAlignment::Leading,
        )?;
        let all_apps = HeaderButton {
            edge: Edge::Right(row.right),
            label: self.text(ALL_APPS),
            glyph: Some((&glyph_edit::CHEVRON_RIGHT, false)),
            target: Target::AllAppsButton,
        };
        let all_apps = self.header_button(context, palette, all_apps)?;
        let edit = self.icon_button(
            context,
            palette,
            all_apps.left - GAP,
            &glyph_edit::PENCIL,
            Target::EditButton,
            true,
        )?;
        let mut hairline_end = edit.left - 8.0;
        if self.style == BarStyle::Console {
            let count = item_count.to_string();
            let count_width = context.measure_text(&count, TextStyle::Label).width;
            let count_box = LogicalRect {
                right: hairline_end,
                left: hairline_end - count_width - 1.0,
                ..row
            };
            context.draw_text(
                &count,
                TextStyle::Label,
                count_box,
                palette.text_tertiary,
                TextAlignment::Trailing,
            )?;
            hairline_end -= count_width + 8.0;
        }
        self.header_hairline(context, palette, row.left + label_width + 8.0, hairline_end)
    }

    /// All apps' row: back to the tiles, the letters button, the count.
    pub(super) fn draw_all_apps_header(
        &mut self,
        context: &mut RenderContext<'_>,
        palette: &Palette,
        geometry: StartGeometry,
    ) -> Result<(), RenderError> {
        let row = self.header_row(geometry);
        let count = match self.apps.known {
            true => self.catalog.count(APP_COUNT, self.apps.apps.len(), []),
            false => String::new(),
        };
        let count_width = context.measure_text(&count, TextStyle::Caption).width;
        context.draw_text(
            &count,
            TextStyle::Caption,
            row,
            palette.text_tertiary,
            TextAlignment::Trailing,
        )?;
        let letters = self.icon_button(
            context,
            palette,
            row.right - count_width - 8.0,
            &glyph_edit::LETTERS,
            Target::LettersButton,
            self.apps.known,
        )?;
        let back = HeaderButton {
            edge: Edge::Left(row.left),
            label: self.text(PINNED),
            glyph: Some((&glyph_edit::CHEVRON_LEFT, true)),
            target: Target::PinnedButton,
        };
        let back = self.header_button(context, palette, back)?;
        self.header_hairline(context, palette, back.right + 8.0, letters.left - 8.0)
    }
}
