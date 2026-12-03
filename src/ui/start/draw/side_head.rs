//! The side panel's head: the person's avatar and name, one control whose
//! plate is held while its menu is open.

// -- Crate Imports --
use crate::config::BarStyle;
use crate::render::theme::Palette;
use crate::render::{Error as RenderError, LogicalRect, RenderContext, TextAlignment, TextStyle};
use crate::ui::start::side_panel::{AXIS, HEAD_BOTTOM, HEAD_TOP, INNER_LEFT, INNER_RIGHT, NAME_LEFT, NAME_RIGHT};
use crate::ui::start::{Start, Target};
use crate::ui::widgets::{AVATAR_SIDE, avatar_box, draw_avatar};

impl Start {
    /// The person at the head: the avatar and the name, one control, its
    /// plate held while its menu is open.
    pub(super) fn draw_side_head(
        &mut self,
        context: &mut RenderContext<'_>,
        palette: &Palette,
        left: f32,
    ) -> Result<(), RenderError> {
        let plate = LogicalRect {
            left: left + INNER_LEFT,
            top: HEAD_TOP,
            right: left + INNER_RIGHT,
            bottom: HEAD_BOTTOM,
        };
        let middle = (HEAD_TOP + HEAD_BOTTOM) / 2.0;
        let field_open = self.editing_account_name();
        if !field_open {
            let held = self.arrange.menu.as_ref().is_some_and(|menu| menu.is_account());
            self.control_plate(context, palette, Target::Account, plate, None, held)?;
        }
        let avatar = avatar_box(self.style, left + AXIS - AVATAR_SIDE / 2.0, middle);
        let picture = self.account.view.picture.clone();
        self.account.picture_missing = draw_avatar(context, palette, (self.style, self.finish()), &picture, avatar)?;
        if field_open {
            return Ok(());
        }
        let style = match self.style {
            BarStyle::Premium => TextStyle::BodyStrong,
            BarStyle::Console => TextStyle::Label,
        };
        let room = LogicalRect {
            left: left + NAME_LEFT,
            right: left + NAME_RIGHT,
            ..plate
        };
        let name = self.account.view.name.as_deref().map(|name| self.styled(name));
        let width = name.as_deref().map_or(0.0, |name| context.measure_text(name, style).width);
        self.account.name_trimmed = width > room.width();
        if let Some(name) = name {
            context.draw_text(&name, style, room, palette.text_primary, TextAlignment::Leading)?;
        }
        self.hits.push((plate, Target::Account));
        Ok(())
    }
}
