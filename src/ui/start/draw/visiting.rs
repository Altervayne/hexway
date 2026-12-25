//! Edit mode's mark on an item this screen shows away from home, in a row
//! it lacks: a 16 DIP plate at the item's top-left, inset 4 (on a tab
//! panel, the well's top-left, clear of its pills), holding the down-to-line
//! glyph; its tip says where the item lives.

// -- Crate Imports --
use crate::config::{BarStyle, StartItem, VisitHome};
use crate::render::theme::Palette;
use crate::render::{Error as RenderError, Fill, LogicalRect, RenderContext, Shape};
use crate::ui::glyphs::place_glyphs;
use crate::ui::start::start_copy::{VISITING_ROW, VISITING_ROWS};
use crate::ui::start::{Start, Target};

const MARK: f32 = 16.0;
const INSET: f32 = 4.0;
/// A tab panel's strip, above its well.
const STRIP: f32 = 44.0;

impl Start {
    /// Where the item at `index` of the page shown lives, when this screen
    /// shows it away from there.
    pub(in crate::ui::start) fn visit_home(&self, index: usize) -> Option<VisitHome> {
        *self.arrange.homes.get(self.page)?.get(index)?
    }

    /// The mark's box on an item drawn at `bounds`.
    fn visiting_mark_box(item: &StartItem, bounds: LogicalRect) -> LogicalRect {
        let (left, top) = match item {
            StartItem::Panel(_) => (bounds.left, bounds.top + STRIP + INSET),
            _ => (bounds.left + INSET, bounds.top + INSET),
        };
        LogicalRect {
            left,
            top,
            right: left + MARK,
            bottom: top + MARK,
        }
    }

    /// The mark on the item at `index`, if it is away from home.
    pub(super) fn draw_visiting_mark(
        &self,
        context: &mut RenderContext<'_>,
        palette: &Palette,
        item: &StartItem,
        bounds: LogicalRect,
        index: usize,
    ) -> Result<(), RenderError> {
        if self.visit_home(index).is_none() {
            return Ok(());
        }
        let palette = self.solid_palette(palette);
        let mark = Self::visiting_mark_box(item, bounds);
        let plate = match self.style {
            BarStyle::Premium => Shape::RoundedRect { bounds: mark, radius: MARK / 2.0 },
            BarStyle::Console => Shape::Chamfer { bounds: mark, cut: 4.0 },
        };
        context.fill_shape(&plate, Fill::Solid(palette.surface_control))?;
        let glyph = LogicalRect {
            left: mark.left + 2.0,
            top: mark.top + 2.0,
            right: mark.right - 2.0,
            bottom: mark.bottom - 2.0,
        };
        context.stroke_glyph(&place_glyphs::VISIT, glyph, palette.text_secondary, self.finish())
    }

    /// The marks' places, for their tips.
    pub(super) fn record_visiting_hits(&mut self, places: &[(usize, LogicalRect)]) {
        for (index, bounds) in places {
            let Some(item) = self.current_items().get(*index) else {
                continue;
            };
            if self.visit_home(*index).is_some() {
                let mark = Self::visiting_mark_box(item, *bounds);
                self.hits.push((mark, Target::Visiting(*index)));
            }
        }
    }

    /// What the mark on the item at `index` says: where it lives, its span
    /// named when it covers several rows.
    pub(in crate::ui::start) fn visiting_tip(&self, index: usize) -> Option<String> {
        let home = self.visit_home(index)?;
        let page = (home.page + 1).to_string();
        let rows = self.geometry().rows.to_string();
        let first = (home.row + 1).to_string();
        Some(match home.rows > 1 {
            true => {
                let last = (home.row + home.rows).to_string();
                self.catalog.fill(VISITING_ROWS, [&first, &last, &page, &rows])
            }
            false => self.catalog.fill(VISITING_ROW, [&first, &page, &rows]),
        })
    }
}
