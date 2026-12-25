//! The side panel's head: the person's avatar and name, one control whose
//! plate is held while its menu is open. Every rect comes from the head's
//! geometry for the layout drawn; the name takes its own style in each, over
//! one line, two, or a "Windows account" line under it. Layouts that keep the
//! account out of the head leave it empty.

// -- Crate Imports --
use crate::config::BarStyle;
use crate::render::theme::Palette;
use crate::render::{Error as RenderError, LogicalRect, RenderContext, TextAlignment, TextStyle};
use crate::ui::start::account::account_words::WINDOWS_ACCOUNT;
use crate::ui::start::account_head::{HeadGeometry, HeadName, NameFace, break_name};
use crate::ui::start::{Start, Target};
use crate::ui::widgets::{avatar_box, draw_avatar};

impl Start {
    /// The person at the head: the avatar and the name, one control, its
    /// plate held while its menu is open.
    pub(super) fn draw_side_head(&mut self, context: &mut RenderContext<'_>, palette: &Palette) -> Result<(), RenderError> {
        let head = self.account_head();
        let Some(plate) = head.plate else {
            return Ok(());
        };
        let field_open = self.editing_account_name();
        if !field_open {
            let held = self.arrange.menu.as_ref().is_some_and(|menu| menu.is_account());
            self.control_plate(context, palette, Target::Account, plate, None, held)?;
        }
        // An avatar over the frame's edge draws after the bite is cut.
        if head.bite.is_none() {
            self.draw_head_avatar(context, palette, &head)?;
        }
        if field_open {
            return Ok(());
        }
        if let Some(name) = head.name {
            self.draw_head_name(context, palette, name)?;
        }
        self.hits.push((head.hit, Target::Account));
        Ok(())
    }

    /// Whether the account stands on a plate: pressed, or its menu open.
    fn account_is_lit(&self) -> bool {
        self.pressed == Some(Target::Account) || self.arrange.menu.as_ref().is_some_and(|menu| menu.is_account())
    }

    /// The avatar in the head's slot; records whether its picture is missing.
    pub(super) fn draw_head_avatar(&mut self, context: &mut RenderContext<'_>, palette: &Palette, head: &HeadGeometry) -> Result<(), RenderError> {
        let slot = head.avatar;
        let avatar = avatar_box(self.style, head.avatar_side, slot.left, (slot.top + slot.bottom) / 2.0);
        let picture = self.account.view.picture.clone();
        self.account.picture_missing = draw_avatar(context, palette, (self.style, self.finish()), &picture, avatar)?;
        Ok(())
    }

    /// The name in its room, and under it the line a two-line head adds.
    /// Records whether the name was trimmed, for its tip.
    pub(super) fn draw_head_name(&mut self, context: &mut RenderContext<'_>, palette: &Palette, head: HeadName) -> Result<(), RenderError> {
        let style = name_style(head.face, self.style);
        let room = head.rect;
        let name = self.account.view.name.as_deref().map(|name| self.styled(name));
        let measure = |context: &RenderContext<'_>, text: &str| context.measure_text(text, style).width;
        let Some(name) = name else {
            self.account.name_trimmed = false;
            return Ok(());
        };
        let (first, rest) = match head.lines {
            1 => (name.as_str(), ""),
            _ => break_name(&name, room.width(), |text| measure(context, text)),
        };
        self.account.name_trimmed = match rest.is_empty() {
            true => measure(context, first) > room.width(),
            false => measure(context, rest) > room.width(),
        };
        let alignment = if head.centred { TextAlignment::Center } else { TextAlignment::Leading };
        let sub = head.sub_line.then(|| self.styled(self.text(WINDOWS_ACCOUNT)));
        if rest.is_empty() && sub.is_none() {
            return context.draw_text(first, style, room, palette.text_primary, alignment);
        }
        let sub_style = match self.style {
            BarStyle::Premium => TextStyle::Caption,
            BarStyle::Console => TextStyle::Label,
        };
        let sub_ink = match self.style {
            BarStyle::Premium => self.plate_palette(palette, self.account_is_lit()).text_secondary,
            BarStyle::Console => palette.text_tertiary,
        };
        let lines = if rest.is_empty() { 1.0 } else { 2.0 };
        let line = style.line_box();
        let sub_height = sub.as_ref().map_or(0.0, |_| sub_style.line_box());
        let mut top = room.top + (room.height() - lines * line - sub_height) / 2.0;
        for text in [first, rest].into_iter().filter(|text| !text.is_empty()) {
            let bounds = LogicalRect { top, bottom: top + line, ..room };
            context.draw_text(text, style, bounds, palette.text_primary, alignment)?;
            top += line;
        }
        if let Some(sub) = sub {
            let bounds = LogicalRect { top, bottom: top + sub_height, ..room };
            context.draw_text(&sub, sub_style, bounds, sub_ink, alignment)?;
        }
        Ok(())
    }
}

/// The text style the name takes in `face`.
fn name_style(face: NameFace, style: BarStyle) -> TextStyle {
    match (face, style) {
        (NameFace::Compact, BarStyle::Premium) => TextStyle::BodyStrong,
        (NameFace::Compact, BarStyle::Console) => TextStyle::Label,
        (NameFace::Row, BarStyle::Premium) => TextStyle::NameRow,
        (NameFace::TwoLines, BarStyle::Premium) => TextStyle::NameTwoLines,
        (NameFace::Stacked, BarStyle::Premium) => TextStyle::NameStacked,
        (NameFace::Row | NameFace::Stacked, BarStyle::Console) => TextStyle::LabelLarge,
        (NameFace::TwoLines, BarStyle::Console) => TextStyle::LabelMedium,
    }
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::name_style;
    use crate::config::BarStyle;
    use crate::render::TextStyle;
    use crate::ui::start::account_head::NameFace;

    #[test]
    fn each_face_takes_its_own_name_style_on_each_bar_style() {
        let premium = |face| name_style(face, BarStyle::Premium);
        let console = |face| name_style(face, BarStyle::Console);
        assert_eq!(premium(NameFace::Compact), TextStyle::BodyStrong);
        assert_eq!(console(NameFace::Compact), TextStyle::Label);
        assert_eq!(premium(NameFace::Row), TextStyle::NameRow);
        assert_eq!(premium(NameFace::TwoLines), TextStyle::NameTwoLines);
        assert_eq!(premium(NameFace::Stacked), TextStyle::NameStacked);
        assert_eq!(console(NameFace::Row), TextStyle::LabelLarge);
        assert_eq!(console(NameFace::Stacked), TextStyle::LabelLarge);
        assert_eq!(console(NameFace::TwoLines), TextStyle::LabelMedium);
    }
}
