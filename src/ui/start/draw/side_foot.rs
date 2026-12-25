//! The side panel's foot, on the page bar's middle line: Gear on the axis
//! and Power on the second column, Power held while its menu is open, and in
//! edit mode "+ Add" after them, outlined, its plate held while its menu is
//! open. In the footer layout the account joins the line (avatar and name on
//! a plate) and Gear and Power move right of it; edit mode keeps the foot
//! without it.

// -- Crate Imports --
use crate::config::BarStyle;
use crate::render::theme::Palette;
use crate::render::{Error as RenderError, LogicalRect, RenderContext, TextAlignment};
use crate::ui::glyphs::{glyph_edit, glyph_set};
use crate::ui::start::side_panel::{ADD_LEFT, ADD_RIGHT, BUTTON};
use crate::ui::start::start_copy::SIDE_ADD;
use crate::ui::start::{Start, Target};
use crate::ui::widgets::{avatar_box, draw_avatar};

impl Start {
    /// Gear and Power, and "+ Add" while the panel can be edited.
    pub(super) fn draw_side_foot(
        &mut self,
        context: &mut RenderContext<'_>,
        palette: &Palette,
        left: f32,
        top: f32,
    ) -> Result<(), RenderError> {
        let settings_glyph = match self.style {
            BarStyle::Premium => &glyph_set::HEXWAY_SETTINGS,
            BarStyle::Console => &glyph_set::HEXWAY_SETTINGS_CONSOLE,
        };
        if self.foot_account() {
            self.draw_foot_account(context, palette)?;
        }
        let (gear_left, power_left) = self.foot_lefts();
        for (button_left, target, glyph, held) in [
            (gear_left, Target::Gear, settings_glyph, false),
            (power_left, Target::Power, &glyph_set::POWER, self.power_menu_open),
        ] {
            let bounds = LogicalRect {
                left: button_left,
                top,
                right: button_left + BUTTON,
                bottom: top + BUTTON,
            };
            self.control_plate(context, palette, target, bounds, None, held)?;
            let ink = match self.hover == Some(target) {
                true => palette.text_primary,
                false => palette.text_secondary,
            };
            let glyph_box = LogicalRect {
                left: bounds.left + 6.0,
                top: bounds.top + 6.0,
                right: bounds.right - 6.0,
                bottom: bounds.bottom - 6.0,
            };
            context.stroke_glyph(glyph, glyph_box, ink, self.finish())?;
            self.hits.push((bounds, target));
        }
        if self.arrange.editing && !self.runs.commands.side_locked {
            self.draw_side_add(context, palette, left, top)?;
        }
        Ok(())
    }

    /// The account on the foot line: its plate (held while its menu is open),
    /// the avatar and the name, one control. While its rename field is open
    /// the field covers the name and the plate goes.
    fn draw_foot_account(&mut self, context: &mut RenderContext<'_>, palette: &Palette) -> Result<(), RenderError> {
        let head = self.account_head();
        let field_open = self.editing_account_name();
        if !field_open {
            let held = self.arrange.menu.as_ref().is_some_and(|menu| menu.is_account());
            self.control_plate(context, palette, Target::Account, head.hit, None, held)?;
        }
        let slot = head.avatar;
        let avatar = avatar_box(self.style, head.avatar_side, slot.left, (slot.top + slot.bottom) / 2.0);
        let picture = self.account.view.picture.clone();
        self.account.picture_missing = draw_avatar(context, palette, (self.style, self.finish()), &picture, avatar)?;
        if field_open {
            return Ok(());
        }
        if let Some(name) = head.name {
            self.draw_head_name(context, palette, name)?;
        }
        self.hits.push((head.hit, Target::Account));
        Ok(())
    }

    /// Edit mode's "+ Add": a plus and "Add" on an outlined plate.
    fn draw_side_add(
        &mut self,
        context: &mut RenderContext<'_>,
        palette: &Palette,
        left: f32,
        top: f32,
    ) -> Result<(), RenderError> {
        let bounds = LogicalRect {
            left: left + ADD_LEFT,
            top,
            right: left + ADD_RIGHT,
            bottom: top + BUTTON,
        };
        let held = self.arrange.menu.as_ref().is_some_and(|menu| menu.opener == Some(Target::SideAdd));
        self.control_plate(context, palette, Target::SideAdd, bounds, None, held)?;
        context.outline_shape(&self.control_shape(bounds), palette.stroke_subtle)?;
        let plus = LogicalRect {
            left: bounds.left + 10.0,
            top: bounds.top + 10.0,
            right: bounds.left + 22.0,
            bottom: bounds.top + 22.0,
        };
        context.stroke_glyph(&glyph_edit::PLUS, plus, palette.text_secondary, self.finish())?;
        let label = LogicalRect {
            left: bounds.left + 30.0,
            right: bounds.right - 8.0,
            ..bounds
        };
        let text = self.styled(self.text(SIDE_ADD));
        let lit = held || self.pressed == Some(Target::SideAdd);
        let ink = self.plate_palette(palette, lit).text_secondary;
        context.draw_text(&text, self.item_style(), label, ink, TextAlignment::Leading)?;
        self.hits.push((bounds, Target::SideAdd));
        Ok(())
    }
}
