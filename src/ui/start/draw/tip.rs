//! Start's tip, in its own layer: the hover card's look over what it names
//! (the person's whole name, an icon's name, a trimmed item, why an item is
//! off, Gear and Power, where an item shown away from home lives).

// -- Crate Imports --
use crate::render::theme::Palette;
use crate::render::{Error as RenderError, LogicalPoint, RenderContext};
use crate::ui::hover_card::paint_card_at;
use crate::ui::start::Start;

impl Start {
    /// The tip showing, in its layer.
    pub(super) fn draw_tip(&self, context: &mut RenderContext<'_>, palette: &Palette) -> Result<(), RenderError> {
        let Some((layout, panel)) = &self.account.tip_drawn else {
            return Ok(());
        };
        let origin = LogicalPoint {
            x: panel.left,
            y: panel.top,
        };
        paint_card_at(context, (layout, self.style, palette), origin)
    }
}
