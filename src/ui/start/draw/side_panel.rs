//! The side panel, drawn over its recessed fill: the account head (the avatar
//! and the name, one control whose menu opens down), the person's items (an
//! action's icon and name, an icon row's cells, a divider's line, "+N"), the
//! line an empty middle says, and Gear and Power on the page bar's middle
//! line. Plates show only pressed, held or focused; hover is the compositor
//! veil. An action's name trims at its end, kept for its tip; an item
//! Windows turned off is dimmed.

// -- Crate Imports --
use crate::config::BarStyle;
use crate::render::theme::Palette;
use crate::render::{Error as RenderError, LogicalRect, RenderContext, TextAlignment, TextStyle};
use crate::ui::glyphs::{draw_listed_glyph, glyph_edit, glyph_set};
use crate::ui::start::commands::{SideSlot, SideTarget};
use crate::ui::start::geometry::StartGeometry;
use crate::ui::start::side_panel::{
    ACTION_HEIGHT, AXIS, BUTTON, GEAR_LEFT, HEAD_BOTTOM, HEAD_TOP, ICON_LEFT, ICON_SIDE, INNER_LEFT, INNER_RIGHT,
    LABEL_LEFT, LABEL_RIGHT, NAME_LEFT, NAME_RIGHT, POWER_LEFT, SidePlace, icon_cell, icon_hit,
};
use crate::ui::start::start_copy::SIDE_EMPTY;
use crate::ui::start::{Start, Target};
use crate::ui::widgets::{AVATAR_SIDE, avatar_box, draw_avatar};

impl Start {
    /// The panel's head, items and foot.
    pub(super) fn draw_side_panel(
        &mut self,
        context: &mut RenderContext<'_>,
        palette: &Palette,
        geometry: StartGeometry,
    ) -> Result<(), RenderError> {
        let left = geometry.side.left;
        self.side_trimmed.clear();
        self.draw_side_head(context, palette, left)?;
        let layout = self.side_layout();
        for place in &layout.slots {
            match self.runs.commands.side.get(place.index).cloned() {
                Some(SideSlot::Action(target)) => self.draw_side_action(context, palette, left, *place, &target)?,
                Some(SideSlot::Icons(entries)) => self.draw_side_icons(context, palette, left, *place, &entries)?,
                Some(SideSlot::Divider) => self.draw_side_divider(context, palette, left, *place)?,
                None => {}
            }
        }
        if let Some(more) = layout.more {
            let row = LogicalRect {
                left: left + INNER_LEFT,
                top: more.top,
                right: left + INNER_RIGHT,
                bottom: more.top + ACTION_HEIGHT,
            };
            self.control_plate(context, palette, Target::SideMore, row, None, false)?;
            let icon = icon_box(left, row);
            context.stroke_glyph(&glyph_edit::MORE, icon, palette.text_secondary, self.finish())?;
            let label = LogicalRect {
                left: left + LABEL_LEFT,
                right: left + LABEL_RIGHT,
                ..row
            };
            let text = format!("+{}", more.count);
            context.draw_text(&text, self.item_style(), label, palette.text_primary, TextAlignment::Leading)?;
            self.hits.push((row, Target::SideMore));
        }
        if layout.slots.is_empty() && layout.more.is_none() && !self.arrange.editing {
            let line = LogicalRect {
                left: left + INNER_LEFT,
                top: layout.top + 12.0,
                right: left + INNER_RIGHT,
                bottom: layout.top + 28.0,
            };
            let words = self.text(SIDE_EMPTY);
            context.draw_text(words, TextStyle::Caption, line, palette.text_tertiary, TextAlignment::Center)?;
        }
        self.draw_side_foot(context, palette, left, layout.foot_top)
    }

    /// The text style an item's name takes.
    fn item_style(&self) -> TextStyle {
        match self.style {
            BarStyle::Premium => TextStyle::Body,
            BarStyle::Console => TextStyle::Label,
        }
    }

    /// The person at the head: the avatar and the name, one control, its
    /// plate held while its menu is open.
    fn draw_side_head(&mut self, context: &mut RenderContext<'_>, palette: &Palette, left: f32) -> Result<(), RenderError> {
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

    /// An action row: its icon on the axis, its name after, trimmed by
    /// measure.
    fn draw_side_action(
        &mut self,
        context: &mut RenderContext<'_>,
        palette: &Palette,
        left: f32,
        place: SidePlace,
        target: &SideTarget,
    ) -> Result<(), RenderError> {
        let control = Target::SideItem(place.index);
        let Some(face) = self.side_face(target) else {
            return Ok(());
        };
        let row = LogicalRect {
            left: left + INNER_LEFT,
            top: place.top,
            right: left + INNER_RIGHT,
            bottom: place.top + ACTION_HEIGHT,
        };
        if !face.off {
            self.control_plate(context, palette, control, row, None, false)?;
        } else if self.focus == Some(control) {
            self.draw_focus(context, palette, row, 6.0)?;
        }
        let (glyph_ink, label_ink) = match (face.off, self.hover == Some(control)) {
            (true, _) => (palette.text_disabled, palette.text_disabled),
            (false, true) => (palette.text_primary, palette.text_primary),
            (false, false) => (palette.text_secondary, palette.text_primary),
        };
        draw_listed_glyph(context, face.glyph, icon_box(left, row), glyph_ink, self.finish())?;
        let label = LogicalRect {
            left: left + LABEL_LEFT,
            right: left + LABEL_RIGHT,
            ..row
        };
        let text = self.styled(&face.label);
        if context.measure_text(&text, self.item_style()).width > label.width() {
            self.side_trimmed.push(control);
        }
        context.draw_text(&text, self.item_style(), label, label_ink, TextAlignment::Leading)?;
        self.hits.push((row, control));
        Ok(())
    }

    /// An icon row: each icon centred in its 40 cell, answering its whole
    /// 48 slot.
    fn draw_side_icons(
        &mut self,
        context: &mut RenderContext<'_>,
        palette: &Palette,
        left: f32,
        place: SidePlace,
        entries: &[SideTarget],
    ) -> Result<(), RenderError> {
        for (entry, target) in entries.iter().enumerate() {
            let control = Target::SideIcon(place.index, entry);
            let Some(face) = self.side_face(target) else {
                continue;
            };
            let cell = icon_cell(place.top, entry);
            let cell = LogicalRect {
                left: left + cell.left,
                right: left + cell.right,
                ..cell
            };
            if !face.off {
                self.control_plate(context, palette, control, cell, None, false)?;
            } else if self.focus == Some(control) {
                self.draw_focus(context, palette, cell, 6.0)?;
            }
            let ink = match (face.off, self.hover == Some(control)) {
                (true, _) => palette.text_disabled,
                (false, true) => palette.text_primary,
                (false, false) => palette.text_secondary,
            };
            let middle = (cell.top + cell.bottom) / 2.0;
            let center = (cell.left + cell.right) / 2.0;
            let icon = LogicalRect {
                left: center - ICON_SIDE / 2.0,
                top: middle - ICON_SIDE / 2.0,
                right: center + ICON_SIDE / 2.0,
                bottom: middle + ICON_SIDE / 2.0,
            };
            draw_listed_glyph(context, face.glyph, icon, ink, self.finish())?;
            self.hits.push((icon_hit(cell), control));
        }
        Ok(())
    }

    /// A divider: one device pixel across the inside, 12 under its slot's
    /// top; console adds a tick in `stroke_strong` at its leading end.
    fn draw_side_divider(
        &self,
        context: &mut RenderContext<'_>,
        palette: &Palette,
        left: f32,
        place: SidePlace,
    ) -> Result<(), RenderError> {
        let scale = context.dpi_scale();
        let pixel = scale.device_pixel();
        let top = scale.snap(place.top + 12.0);
        let line = LogicalRect {
            left: left + INNER_LEFT,
            top,
            right: left + INNER_RIGHT,
            bottom: top + pixel,
        };
        context.fill_rect(line, palette.stroke_subtle)?;
        if self.style == BarStyle::Console {
            let tick = LogicalRect {
                right: line.left + 6.0,
                ..line
            };
            context.fill_rect(tick, palette.stroke_strong)?;
        }
        Ok(())
    }

    /// Gear and Power, on the axis and the second column, Power held while
    /// its menu is open.
    fn draw_side_foot(
        &mut self,
        context: &mut RenderContext<'_>,
        palette: &Palette,
        left: f32,
        top: f32,
    ) -> Result<(), RenderError> {
        let settings_glyph = match self.style {
            BarStyle::Premium => &glyph_set::SETTINGS,
            BarStyle::Console => &glyph_set::SETTINGS_CONSOLE,
        };
        for (offset, target, glyph, held) in [
            (GEAR_LEFT, Target::Gear, settings_glyph, false),
            (POWER_LEFT, Target::Power, &glyph_set::POWER, self.power_menu_open),
        ] {
            let bounds = LogicalRect {
                left: left + offset,
                top,
                right: left + offset + BUTTON,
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
        Ok(())
    }
}

/// An action row's icon box: 20 on the panel's axis, centred on the row.
fn icon_box(left: f32, row: LogicalRect) -> LogicalRect {
    let middle = (row.top + row.bottom) / 2.0;
    LogicalRect {
        left: left + ICON_LEFT,
        top: middle - ICON_SIDE / 2.0,
        right: left + ICON_LEFT + ICON_SIDE,
        bottom: middle + ICON_SIDE / 2.0,
    }
}
