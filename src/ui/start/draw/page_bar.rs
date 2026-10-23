//! The page bar, the grid column's foot: the page indicator centred under
//! the grid, or in its place the line a change, the picks or a failed save
//! says. No fill and no hairline: the side panel's foot shares its line. One
//! page draws nothing, and All apps draws only the lines.

// -- Crate Imports --
use crate::render::theme::Palette;
use crate::render::{Error as RenderError, RenderContext};
use crate::ui::start::Start;
use crate::ui::start::geometry::StartGeometry;

impl Start {
    pub(super) fn draw_page_bar(
        &mut self,
        context: &mut RenderContext<'_>,
        palette: &Palette,
        geometry: StartGeometry,
    ) -> Result<(), RenderError> {
        let bar = geometry.bar;
        if self.arrange.footer.is_some() || self.picks_shown() {
            self.draw_footer_line(context, palette, bar)
        } else if self.arrange.save_failed {
            self.draw_save_failure(context, palette, bar)
        } else if self.arrange.all_apps.is_none() {
            self.draw_page_indicator(context, palette, bar)
        } else {
            Ok(())
        }
    }
}
