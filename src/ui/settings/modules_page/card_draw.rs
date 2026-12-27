//! Drawing the page's lines and cards. A module not added keeps its picture
//! and its logo in colour; only its state is quiet, after a dashed hexagon.

// -- Crate Imports --
use super::layout::{
    HEAD, HEAD_TOP, HOW_GAP, LINE, MARK_ROOM, ModuleCard, ModulesBlock, PADDING, PICTURE, PICTURE_PADDING, WHAT_TOP,
};
use crate::config::BarStyle;
use crate::render::theme::Palette;
use crate::render::{Color, Error as RenderError, Fill, LogicalPoint, LogicalRect, RenderContext, TextAlignment, TextStyle};
use crate::ui::controls::{BUTTON_HEIGHT, ButtonKind, button_width};
use crate::ui::copy::{NOT_ADDED_SHORT, SHOW_ITS_CARD};
use crate::ui::glyphs::glyph_edit::CHECK;
use crate::ui::glyphs::draw_module_logo;
use crate::ui::settings::content_draw::shifted;
use crate::ui::settings::layout::rect;
use crate::ui::settings::pages::Page;
use crate::ui::settings::pictures::Picture;
use crate::ui::settings::row_controls::RowButton;
use crate::ui::settings::rows::RowId;
use crate::ui::settings::target::Target;
use crate::ui::settings::{SettingsView, copy};
use crate::ui::ModuleLogo;
use crate::ui::ring::dashes;

/// The mark of a module not added, and its dashes.
const MARK: f32 = 16.0;
const DASH: f32 = 2.1;

impl SettingsView {
    pub(in crate::ui) fn draw_modules_block(
        &mut self,
        context: &mut RenderContext<'_>,
        palette: &Palette,
        part: &ModulesBlock,
        by: f32,
    ) -> Result<(), RenderError> {
        match part {
            ModulesBlock::Line { bounds, lines, marked } => {
                let mut at = shifted(*bounds, by);
                let ink = if *marked { palette.text_primary } else { palette.text_secondary };
                if *marked {
                    self.draw_reason_mark(context, palette, LogicalRect { bottom: at.top + LINE, ..at })?;
                    at.left += MARK_ROOM;
                }
                draw_lines(context, lines, at, ink)
            }
            ModulesBlock::Card(card) => self.draw_module_card(context, palette, card, shifted(card.bounds, by)),
        }
    }

    fn draw_module_card(
        &mut self,
        context: &mut RenderContext<'_>,
        palette: &Palette,
        card: &ModuleCard,
        bounds: LogicalRect,
    ) -> Result<(), RenderError> {
        let shape = self.plate(bounds, 8.0);
        let edge = if self.style == BarStyle::Console { palette.stroke_strong } else { palette.stroke_subtle };
        context.fill_shape(&shape, Fill::Solid(palette.surface_raised))?;
        context.outline_shape(&shape, edge)?;
        if card.pointed {
            let ring = rect(bounds.left - 1.0, bounds.top - 1.0, bounds.right + 1.0, bounds.bottom + 1.0);
            context.stroke_shape(&self.plate(ring, 9.0), 2.0, palette.accent)?;
        }
        let top = bounds.top + PICTURE_PADDING;
        let picture = rect(bounds.left + PICTURE_PADDING, top, bounds.right - PICTURE_PADDING, top + PICTURE);
        let place = (RowId::ModuleCards, card.module as usize);
        self.draw_kept(context, place, (picture, self.plate(picture, 6.0)), &Picture::Module(*palette, card.module))?;
        let (left, right) = (bounds.left + PADDING, bounds.right - PADDING);
        let head = rect(left, bounds.top + HEAD_TOP, right, bounds.top + HEAD_TOP + HEAD);
        let logo = LogicalRect { right: left + HEAD, ..head };
        draw_module_logo(context, logo, ModuleLogo::of(card.module), &palette.logo, 1.0)?;
        let name = LogicalRect { left: logo.right + 8.0, ..head };
        context.draw_text(card.module.name(), TextStyle::BodyStrong, name, palette.text_primary, TextAlignment::Leading)?;
        draw_lines(context, &card.what, rect(left, bounds.top + WHAT_TOP, right, bounds.bottom), palette.text_secondary)?;
        let foot = shifted(card.foot(), bounds.top - card.bounds.top);
        self.draw_card_foot(context, palette, card, foot)?;
        if !card.how.is_empty() {
            let scale = context.dpi_scale();
            let rule = scale.snap(foot.bottom + HOW_GAP / 2.0);
            context.fill_rect(rect(left, rule, right, rule + scale.device_pixel()), palette.stroke_subtle)?;
            draw_lines(context, &card.how, rect(left, foot.bottom + HOW_GAP, right, bounds.bottom), palette.text_primary)?;
        }
        Ok(())
    }

    /// Whether the module is added, and what can be done about it: its
    /// settings, where it has a page, or how to add it.
    fn draw_card_foot(
        &mut self,
        context: &mut RenderContext<'_>,
        palette: &Palette,
        card: &ModuleCard,
        foot: LogicalRect,
    ) -> Result<(), RenderError> {
        let middle = (foot.top + foot.bottom) / 2.0;
        let mark = rect(foot.left, middle - MARK / 2.0, foot.left + MARK, middle + MARK / 2.0);
        let (words, ink) = if card.added {
            context.stroke_glyph(&CHECK, mark, palette.text_primary, self.finish())?;
            (copy::MODULE_ADDED, palette.text_primary)
        } else {
            draw_missing_mark(context, mark, palette.text_tertiary)?;
            (NOT_ADDED_SHORT, palette.text_tertiary)
        };
        let state = LogicalRect { left: foot.left + MARK_ROOM, ..foot };
        context.draw_text(self.catalog.text(words), TextStyle::Caption, state, ink, TextAlignment::Leading)?;
        let label = match (card.added, Page::of_module(card.module)) {
            (true, None) => return Ok(()),
            (true, Some(_)) => copy::MODULE_SETTINGS,
            (false, _) => copy::MODULE_HOW,
        };
        let label = self.catalog.text(label);
        let half = BUTTON_HEIGHT / 2.0;
        let bounds = rect(foot.right - button_width(context, label, false), middle - half, foot.right, middle + half);
        let button = RowButton { label, target: Target::ModuleButton(card.module), kind: ButtonKind::Plain, disabled: false };
        self.draw_row_button(context, palette, bounds, button)
    }

    /// A search result's words when its module is not added: the module, and
    /// that the result leads to its card.
    pub(in crate::ui) fn draw_missing_result(
        &self,
        context: &mut RenderContext<'_>,
        palette: &Palette,
        words: &str,
        line: LogicalRect,
    ) -> Result<(), RenderError> {
        let mark = LogicalRect { right: line.left + MARK, ..line };
        draw_missing_mark(context, mark, palette.text_secondary)?;
        let said = LogicalRect { left: line.left + MARK_ROOM, ..line };
        context.draw_text(words, TextStyle::Caption, said, palette.text_secondary, TextAlignment::Leading)?;
        let link = self.catalog.text(SHOW_ITS_CARD);
        let left = said.left + context.measure_text(words, TextStyle::Caption).width.ceil() + 4.0;
        let at = LogicalRect { left, right: left + context.measure_text(link, TextStyle::Caption).width.ceil(), ..line };
        context.draw_text(link, TextStyle::Caption, LogicalRect { right: line.right, ..at }, palette.text_primary, TextAlignment::Leading)?;
        let scale = context.dpi_scale();
        let under = scale.snap(at.bottom - 1.0);
        context.fill_rect(rect(at.left, under, at.right, under + scale.device_pixel()), palette.text_primary)
    }
}

/// A dashed hexagon holding a plus, in `bounds`: a module not added.
pub(in crate::ui::settings) fn draw_missing_mark(context: &mut RenderContext<'_>, bounds: LogicalRect, ink: Color) -> Result<(), RenderError> {
    // The figure's own square is 20 wide.
    let scale = bounds.width() / 20.0;
    let at = |x: f32, y: f32| LogicalPoint { x: bounds.left + x * scale, y: bounds.top + y * scale };
    let corners = [(10.0, 1.5), (17.4, 5.75), (17.4, 14.25), (10.0, 18.5), (2.6, 14.25), (2.6, 5.75)].map(|(x, y)| at(x, y));
    for (from, to) in dashes(&corners, DASH) {
        context.draw_line(from, to, 1.2, ink)?;
    }
    context.draw_line(at(10.0, 6.5), at(10.0, 13.5), 1.3, ink)?;
    context.draw_line(at(6.5, 10.0), at(13.5, 10.0), 1.3, ink)
}

/// `lines` from the top of `at`.
fn draw_lines(context: &mut RenderContext<'_>, lines: &[String], at: LogicalRect, ink: Color) -> Result<(), RenderError> {
    for (index, line) in lines.iter().enumerate() {
        let top = at.top + index as f32 * LINE;
        context.draw_text(line, TextStyle::Caption, rect(at.left, top, at.right, top + LINE), ink, TextAlignment::Leading)?;
    }
    Ok(())
}
