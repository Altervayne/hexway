//! The page rail: a raised panel with a hairline along its right edge, the
//! search field at its top, then every page with its subpages indented
//! under it on a guide line, About at the foot. The page shown takes the
//! accent wash and a short accent rail, the only orange in the rail but the
//! modules' logos; its parent turns bright with no plate, and takes the mark
//! while its list is closed. While a search runs, no page is
//! marked. A list taller than its room scrolls on its own, with a thumb and
//! a hairline at the end that hides pages.

// -- Crate Imports --
use super::SettingsView;
use super::copy;
use super::geometry::{RAIL_WIDTH, SEARCH_FIELD};
use super::pages::Page;
use super::rail_items::{GUIDE_LEFT, RailItem, about_plate, list_room, list_scroll_limit, reveal};
use super::target::Target;
use crate::config::BarStyle;
use crate::render::theme::Palette;
use crate::render::{
    Color, Error as RenderError, Fill, GlyphFinish, LogicalRect, RenderContext, Shape, TextAlignment,
    TextStyle,
};
use crate::ui::ModuleLogo;
use crate::ui::controls::{FieldLook, draw_focus_ring, draw_text_field};
use crate::ui::glyphs::{draw_listed_glyph, draw_module_logo, glyph_edit, glyph_set, glyph_tools};

impl SettingsView {
    /// Draw the rail in `bounds`.
    pub(in crate::ui) fn draw_rail(
        &mut self,
        context: &mut RenderContext<'_>,
        palette: &Palette,
        bounds: LogicalRect,
    ) -> Result<(), RenderError> {
        context.fill_rect(bounds, palette.surface_raised)?;
        let scale = context.dpi_scale();
        let edge = LogicalRect {
            left: scale.snap(RAIL_WIDTH) - scale.device_pixel(),
            right: scale.snap(RAIL_WIDTH),
            ..bounds
        };
        context.fill_rect(edge, self.divider_ink(palette))?;
        self.draw_search_field(context, palette)?;
        let items = self.listed_pages();
        let room = list_room(bounds.bottom);
        // On whole device pixels, so the plates stay crisp as the list scrolls.
        let limit = scale.snap(list_scroll_limit(&items, bounds.bottom));
        let marked = self.marked_page(&items);
        if std::mem::take(&mut self.rail_reveal) {
            self.reveal_marked(&items, marked, room);
        }
        self.rail_scroll = scale.snap(self.rail_scroll).clamp(0.0, limit);
        self.rail_limit = limit;
        let by = -self.rail_scroll;
        let list = LogicalRect {
            top: room.0,
            bottom: room.1,
            right: edge.left,
            ..bounds
        };
        context.with_clip(list, |context| {
            self.draw_guides(context, palette, &items, by)?;
            for item in &items {
                let plate = LogicalRect {
                    top: item.plate.top + by,
                    bottom: item.plate.bottom + by,
                    ..item.plate
                };
                // A row out of view answers nothing; its chevron stays a
                // stop of the keyboard's, which brings it back.
                let top = plate.top.clamp(list.top, list.bottom);
                let hit = LogicalRect { top, bottom: plate.bottom.clamp(top, list.bottom), ..plate };
                let fold = LogicalRect { left: item.fold_plate().left, ..hit };
                if hit.height() > 0.0 {
                    let row = LogicalRect { right: item.fold.map_or(hit.right, |_| fold.left), ..hit };
                    self.draw_rail_item(context, palette, item, (plate, row, marked))?;
                }
                if let Some(open) = item.fold {
                    self.draw_fold(context, palette, (item.page, open), (item.fold_plate().top + by, fold))?;
                }
            }
            Ok(())
        })?;
        let line = |top: f32| LogicalRect {
            top: scale.snap(top),
            bottom: scale.snap(top) + scale.device_pixel(),
            ..list
        };
        if self.rail_scroll > 0.0 {
            context.fill_rect(line(list.top), palette.stroke_subtle)?;
        }
        if self.rail_scroll < limit {
            context.fill_rect(line(list.bottom - scale.device_pixel()), palette.stroke_subtle)?;
        }
        if limit > 0.0 {
            let content = list.height() + limit;
            let length = (list.height() * list.height() / content).max(32.0);
            let top = list.top + (list.height() - length) * (self.rail_scroll / limit);
            let thumb = LogicalRect {
                left: RAIL_WIDTH - 8.0,
                top,
                right: RAIL_WIDTH - 4.0,
                bottom: top + length,
            };
            let shape = Shape::RoundedRect { bounds: thumb, radius: 2.0 };
            context.fill_shape(&shape, Fill::Solid(palette.stroke_strong))?;
        }
        let about = RailItem {
            page: Page::About,
            plate: about_plate(bounds.bottom),
            child: false,
            fold: None,
        };
        self.draw_rail_item(context, palette, &about, (about.plate, about.plate, marked))
    }

    /// Scroll the list to the page marked and, on Modules and its pages, to
    /// as many of theirs as fit with it; to a focused chevron's row.
    fn reveal_marked(&mut self, items: &[RailItem], marked: Option<Page>, room: (f32, f32)) {
        let focused = match self.focus {
            Some(Target::Fold(page)) => Some(page),
            _ => marked,
        };
        let Some(shown) = items.iter().find(|item| Some(item.page) == focused) else {
            return;
        };
        let modules = shown.page == Page::Modules || shown.page.module().is_some();
        if let Some(last) = items.iter().rfind(|item| modules && item.page.module().is_some()) {
            self.rail_scroll = reveal(self.rail_scroll, last.plate, room);
        }
        self.rail_scroll = reveal(self.rail_scroll, shown.plate, room);
    }

    /// The chevron that opens and closes a page's list, on its own plate at
    /// `top`, answering in `hit`.
    fn draw_fold(
        &mut self,
        context: &mut RenderContext<'_>,
        palette: &Palette,
        (page, open): (Page, bool),
        (top, hit): (f32, LogicalRect),
    ) -> Result<(), RenderError> {
        let target = Target::Fold(page);
        self.hits.push((hit, target));
        if hit.height() <= 0.0 {
            return Ok(());
        }
        let plate = LogicalRect { top, right: hit.left + 28.0, bottom: top + 28.0, ..hit };
        let hovered = self.hover == Some(target);
        if hovered {
            context.fill_shape(&self.plate(plate, 4.0), Fill::Solid(palette.surface_pressed))?;
        }
        let glyph = LogicalRect { left: plate.left + 6.0, top: top + 6.0, right: plate.left + 22.0, bottom: top + 22.0 };
        let chevron = if open { &glyph_tools::CHEVRON_DOWN } else { &glyph_edit::CHEVRON_RIGHT };
        let ink = if hovered { palette.text_primary } else { palette.text_secondary };
        context.stroke_glyph(chevron, glyph, ink, self.finish())?;
        if self.shows_focus(target) {
            draw_focus_ring(context, palette, self.style, plate, 4.0)?;
        }
        Ok(())
    }

    /// The search field at the rail's top.
    fn draw_search_field(&mut self, context: &mut RenderContext<'_>, palette: &Palette) -> Result<(), RenderError> {
        let searching = self.field.as_ref().is_some_and(|field| field.row.is_none());
        let look = FieldLook {
            text: self.search.text(),
            placeholder: self.catalog.text(copy::FIND_A_SETTING),
            editing: searching.then_some(&self.search),
            refused: false,
            disabled: false,
            lead: 22.0,
            scroll: self.text_pointer.scroll(),
        };
        let caret = draw_text_field(context, palette, self.style, SEARCH_FIELD, &look)?;
        if searching {
            self.caret = caret;
        }
        let glyph = LogicalRect {
            left: SEARCH_FIELD.left + 10.0,
            top: SEARCH_FIELD.top + 10.0,
            right: SEARCH_FIELD.left + 26.0,
            bottom: SEARCH_FIELD.top + 26.0,
        };
        context.stroke_glyph(&glyph_set::SEARCH, glyph, palette.text_secondary, self.finish())?;
        if self.shows_focus(Target::Search) && !searching {
            draw_focus_ring(context, palette, self.style, SEARCH_FIELD, 6.0)?;
        }
        self.hits.push((SEARCH_FIELD, Target::Search));
        Ok(())
    }

    /// The 1 device pixel guide under each parent's glyph, from its plate to
    /// its last subpage's middle.
    fn draw_guides(
        &self,
        context: &mut RenderContext<'_>,
        palette: &Palette,
        items: &[RailItem],
        by: f32,
    ) -> Result<(), RenderError> {
        let scale = context.dpi_scale();
        for (index, parent) in items.iter().enumerate().filter(|(_, item)| !item.child) {
            let Some(last) = items[index + 1..].iter().take_while(|item| item.child).last() else {
                continue;
            };
            let left = scale.snap(GUIDE_LEFT);
            let guide = LogicalRect {
                left,
                top: parent.plate.bottom + by,
                right: left + scale.device_pixel(),
                bottom: scale.snap((last.plate.top + last.plate.bottom) / 2.0 + by),
            };
            context.fill_rect(guide, palette.stroke_subtle)?;
        }
        Ok(())
    }

    /// One page's plate, its glyph or its module's logo (another subpage has
    /// neither) and its name, answering in `hit`: the part of the plate the
    /// list shows. `marked` is the page the rail marks.
    fn draw_rail_item(
        &mut self,
        context: &mut RenderContext<'_>,
        palette: &Palette,
        item: &RailItem,
        (plate, hit, marked): (LogicalRect, LogicalRect, Option<Page>),
    ) -> Result<(), RenderError> {
        let target = Target::Nav(item.page);
        let selected = marked == Some(item.page);
        let inside = marked.and_then(Page::parent) == Some(item.page);
        let module = item.page.module();
        let shape = self.plate(plate, 6.0);
        let center = (plate.top + plate.bottom) / 2.0;
        if selected {
            context.fill_shape(&shape, Fill::Solid(palette.accent_wash))?;
            let tick = LogicalRect {
                left: plate.left + 6.0,
                top: center - 8.0,
                right: plate.left + 9.0,
                bottom: center + 8.0,
            };
            context.fill_rect(tick, palette.accent)?;
        } else if self.hover == Some(target) {
            context.fill_shape(&shape, Fill::Solid(palette.surface_control))?;
        }
        let ink: Color = match (selected || inside || self.hover == Some(target), item.child && module.is_none()) {
            (true, _) => palette.text_primary,
            (false, true) => palette.text_tertiary,
            (false, false) => palette.text_secondary,
        };
        if let Some(module) = module {
            let mark = LogicalRect { left: plate.left + 36.0, top: center - 8.0, right: plate.left + 52.0, bottom: center + 8.0 };
            draw_module_logo(context, mark, ModuleLogo::of(module), &palette.logo, 1.0)?;
        } else if !item.child {
            let glyph_box = LogicalRect {
                left: plate.left + 16.0,
                top: center - 10.0,
                right: plate.left + 36.0,
                bottom: center + 10.0,
            };
            draw_listed_glyph(context, item.page.glyph(), glyph_box, ink, &palette.logo, self.finish())?;
        }
        let label = LogicalRect {
            left: plate.left + if module.is_some() { 60.0 } else { 48.0 },
            right: item.fold.map_or(plate.right, |_| hit.right),
            ..plate
        };
        context.draw_text(self.catalog.text(item.page.name()), TextStyle::Body, label, ink, TextAlignment::Leading)?;
        if self.shows_focus(target) {
            draw_focus_ring(context, palette, self.style, shape.bounds(), 6.0)?;
        }
        self.hits.push((hit, target));
        Ok(())
    }

    /// The colour of the rail's edge and the title bar's foot: the cards'
    /// outline on premium, the frames' colour on console.
    pub(in crate::ui) fn divider_ink(&self, palette: &Palette) -> Color {
        match self.style {
            BarStyle::Premium => palette.stroke_subtle,
            BarStyle::Console => palette.stroke_strong,
        }
    }

    /// The glyph finish this style draws with.
    pub(in crate::ui) fn finish(&self) -> GlyphFinish {
        match self.style {
            BarStyle::Premium => GlyphFinish::Round,
            BarStyle::Console => GlyphFinish::Square,
        }
    }
}
