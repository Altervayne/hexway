//! The person in the footer, drawn as one control: the avatar and the name
//! the application handed Start, under the control's plate (pressed, or held
//! while its menu is open) and focus ring, and its hit from the avatar to the
//! name's end. The name trims at its end; whether it did is kept for the tip.
//! While the name field is open the field stands in the name's place.

// -- Crate Imports --
use crate::config::BarStyle;
use crate::render::theme::Palette;
use crate::render::{Error as RenderError, LogicalPoint, LogicalRect, RenderContext, TextAlignment, TextStyle};
use crate::ui::hover_card::paint_card_at;
use crate::ui::start::geometry::SIDE_INSET;
use crate::ui::start::{Start, Target};
use crate::ui::widgets::{avatar_box, draw_avatar};

/// Where the name starts, and how far left of the avatar the control's
/// plate reaches.
const NAME_LEFT: f32 = 52.0;
const PLATE_LEFT: f32 = 12.0;
const PLATE_HEIGHT: f32 = 32.0;

impl Start {
    /// The person in the footer: the avatar and the name, one control.
    pub(super) fn draw_person(
        &mut self,
        context: &mut RenderContext<'_>,
        palette: &Palette,
        footer: LogicalRect,
    ) -> Result<(), RenderError> {
        let middle = (footer.top + footer.bottom) / 2.0;
        let style = match self.style {
            BarStyle::Premium => TextStyle::Body,
            BarStyle::Console => TextStyle::Label,
        };
        let room = LogicalRect {
            left: NAME_LEFT,
            top: footer.top,
            right: footer.right / 2.0 - 60.0,
            bottom: footer.bottom,
        };
        let name = self.account.view.name.as_deref().map(|name| self.styled(name));
        let width = name.as_deref().map_or(0.0, |name| context.measure_text(name, style).width);
        self.account.name_trimmed = width > room.width();
        let right = match name {
            Some(_) => (NAME_LEFT + width.min(room.width()) + 8.0).ceil(),
            None => SIDE_INSET + 32.0,
        };
        let bounds = LogicalRect {
            left: PLATE_LEFT,
            top: middle - PLATE_HEIGHT / 2.0,
            right,
            bottom: middle + PLATE_HEIGHT / 2.0,
        };
        let field_open = self.editing_account_name();
        if !field_open {
            let held = self.arrange.menu.as_ref().is_some_and(|menu| menu.is_account());
            self.control_plate(context, palette, Target::Account, bounds, None, held)?;
        }
        let avatar = avatar_box(self.style, SIDE_INSET, middle);
        let picture = self.account.view.picture.clone();
        self.account.picture_missing = draw_avatar(context, palette, (self.style, self.finish()), &picture, avatar)?;
        if field_open {
            return Ok(());
        }
        if let Some(name) = name {
            context.draw_text(&name, style, room, palette.text_primary, TextAlignment::Leading)?;
        }
        self.hits.push((bounds, Target::Account));
        Ok(())
    }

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
