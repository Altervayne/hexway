//! The hive's arrangement drawn on the screen map: the connected screens in
//! true proportion, each member in its zone with its title where it fits, a
//! closed member's zone faint, the lead outlined.

// -- Crate Imports --
use super::super::super::SettingsView;
use super::open_hive;
use crate::render::theme::Palette;
use crate::render::{Error as RenderError, Fill, LogicalRect, RenderContext, TextAlignment, TextStyle};
use crate::ui::controls::desktop_layout;

impl SettingsView {
    /// The open hive's arrangement in `bounds`.
    pub(super) fn draw_hive_map(
        &mut self,
        context: &mut RenderContext<'_>,
        palette: &Palette,
        bounds: LogicalRect,
    ) -> Result<(), RenderError> {
        let boxes: Vec<_> = self.model.screens.iter().map(|screen| screen.bounds).collect();
        let screens = desktop_layout(&boxes, bounds, 4.0);
        for screen in &screens {
            context.fill_shape(&self.plate(*screen, 4.0), Fill::Solid(palette.surface_base))?;
            context.outline_shape(&self.plate(*screen, 4.0), palette.stroke_strong)?;
        }
        let Some(hive) = open_hive(&self.model).cloned() else {
            return Ok(());
        };
        for zone in &hive.zones {
            let Some(screen) = self
                .model
                .screens
                .iter()
                .position(|line| line.device_name.eq_ignore_ascii_case(&zone.screen))
                .and_then(|index| screens.get(index))
            else {
                continue;
            };
            let [left, top, width, height] = zone.rect;
            let area = LogicalRect {
                left: (screen.left + screen.width() * left + 1.0).round(),
                top: (screen.top + screen.height() * top + 1.0).round(),
                right: (screen.left + screen.width() * (left + width) - 1.0).round(),
                bottom: (screen.top + screen.height() * (top + height) - 1.0).round(),
            };
            let Some(member) = hive.members.get(zone.member) else {
                continue;
            };
            let plate = self.plate(area, 4.0);
            let fill = if member.open {
                palette.plate_hover
            } else {
                palette.surface_control.with_alpha(0.5)
            };
            context.fill_shape(&plate, Fill::Solid(fill))?;
            if member.lead {
                context.outline_shape(&plate, palette.text_primary)?;
            }
            if area.width() >= 48.0 && area.height() >= 24.0 {
                let ink = if member.open {
                    palette.text_primary
                } else {
                    palette.text_tertiary
                };
                let words = LogicalRect {
                    left: area.left + 6.0,
                    right: area.right - 6.0,
                    ..area
                };
                context.draw_text(&member.title, TextStyle::Caption, words, ink, TextAlignment::Center)?;
            }
        }
        Ok(())
    }
}
