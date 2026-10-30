//! Drawing a window list surface's window and app rows: the icon one pixel to
//! one pixel (the initial on a plate until it arrives), the title, the active
//! window's neutral rail, "Not responding" after a hung window's title, the
//! close button on a marked window row, and an app's window count with
//! "wants you" when it wants attention, its app's badges and the plate of its
//! call on each; and the icons every row of the surface wants, the hive
//! card's members and the capture panel's windows included.

// -- Crate Imports --
use super::flyout::WindowFlyout;
use super::rows::FlyoutRow;
use crate::render::theme::Palette;
use crate::render::{
    DpiScale, Error as RenderError, Fill, LogicalRect, RenderContext, Shape, TextAlignment,
    TextStyle,
};
use crate::ui::copy::{NOT_RESPONDING, WANTS_YOU};
use crate::ui::glyphs::glyph_edit::CLOSE;
use crate::ui::glyphs::waits_for;
use crate::ui::start::{IconOf, IconRequest, drawn_keys, icon_key};

impl WindowFlyout {
    /// Whether a row draws the own icon of the window with `bits`.
    pub fn shows_window_icon(&self, bits: isize) -> bool {
        let of_window = |icon: &Option<IconOf>| matches!(icon, Some(IconOf::Window { bits: shown, .. }) if *shown == bits);
        self.rows.iter().any(|row| match row {
            FlyoutRow::Window { own_icon: icon, .. } | FlyoutRow::Member { icon, .. } | FlyoutRow::Check { icon, .. } => of_window(icon),
            _ => false,
        })
    }

    /// The icons the rows want, at the pixel size they draw at.
    pub fn wanted_icons(&self, scale: DpiScale) -> Vec<IconRequest> {
        let mut wanted: Vec<IconRequest> = Vec::new();
        for row in &self.rows {
            let (icons, side) = match row {
                FlyoutRow::Window { own_icon, icon, .. } => ([own_icon, icon], 16.0),
                FlyoutRow::App { icon, .. } => ([&None, icon], 24.0),
                FlyoutRow::JumpHeader { icon, .. } => ([&None, icon], 16.0),
                FlyoutRow::Member { icon, .. } | FlyoutRow::Check { icon, .. } => {
                    ([&None, icon], 16.0)
                }
                _ => continue,
            };
            for of in icons.into_iter().flatten() {
                let pixels = scale.logical_to_physical(side).max(1) as u32;
                let key = icon_key(of, pixels);
                if !wanted.iter().any(|request| request.key == key) {
                    wanted.push(IconRequest {
                        key,
                        of: of.clone(),
                        pixels,
                    });
                }
            }
        }
        self.wanted_card_icons(scale, &mut wanted);
        self.wanted_jump_icons(scale, &mut wanted);
        wanted
    }

    /// A window row in its head box.
    pub(super) fn draw_window_row(
        &self,
        context: &mut RenderContext<'_>,
        palette: &Palette,
        index: usize,
        head: LogicalRect,
    ) -> Result<(), RenderError> {
        let FlyoutRow::Window {
            own_icon,
            icon,
            initial,
            title,
            active,
            hung,
            closable,
            ..
        } = &self.rows[index]
        else {
            return Ok(());
        };
        let marked = self.selected == Some(index);
        let middle = (head.top + head.bottom) / 2.0;
        let text_left = head.left + 8.0 + 16.0 + 12.0;
        let icons = [own_icon.as_ref(), icon.as_ref()];
        self.draw_row_call(context, palette, index, head)?;
        self.draw_icon(context, palette, &icons, *initial, head, 16.0)?;
        self.draw_row_overlay(context, index, head, 16.0)?;
        if *active {
            let rail = LogicalRect {
                left: head.left,
                top: middle - 8.0,
                right: head.left + 3.0,
                bottom: middle + 8.0,
            };
            context.fill_shape(
                &Shape::RoundedRect {
                    bounds: rail,
                    radius: 1.5,
                },
                Fill::Solid(palette.active_line),
            )?;
        }
        let mut right = head.right - 8.0;
        if marked && *closable {
            let close = Self::close_box(head);
            right = close.left - 8.0;
            let hovered = self.close_marked(index);
            if hovered {
                context.fill_shape(
                    &self.plate(close, 4.0),
                    Fill::Solid(palette.surface_pressed),
                )?;
            }
            let glyph_box = LogicalRect {
                left: close.left + 6.0,
                top: close.top + 6.0,
                right: close.right - 6.0,
                bottom: close.bottom - 6.0,
            };
            let color = if hovered {
                palette.text_primary
            } else {
                palette.text_secondary
            };
            context.stroke_glyph(&CLOSE, glyph_box, color, self.finish())?;
        }
        if *hung {
            let suffix = self.catalog.text(NOT_RESPONDING);
            let width = context.measure_text(suffix, TextStyle::Caption).width;
            let suffix_box = LogicalRect {
                left: (right - width).max(text_left),
                right,
                ..head
            };
            context.draw_text(
                suffix,
                TextStyle::Caption,
                suffix_box,
                palette.text_tertiary,
                TextAlignment::Leading,
            )?;
            right = suffix_box.left - 6.0;
        }
        right = self.draw_row_words(context, palette, index, head, right)?;
        let title_box = LogicalRect {
            left: text_left,
            right: right.max(text_left),
            ..head
        };
        context.draw_text(
            title,
            TextStyle::Body,
            title_box,
            palette.text_primary,
            TextAlignment::Leading,
        )
    }

    /// An app row of the overflow list in its head box.
    pub(super) fn draw_app_row(
        &self,
        context: &mut RenderContext<'_>,
        palette: &Palette,
        (index, head): (usize, LogicalRect),
        row: &FlyoutRow,
    ) -> Result<(), RenderError> {
        let FlyoutRow::App {
            icon,
            initial,
            name,
            windows,
            attention,
            ..
        } = row
        else {
            return Ok(());
        };
        self.draw_row_call(context, palette, index, head)?;
        self.draw_icon(context, palette, &[icon.as_ref()], *initial, head, 24.0)?;
        self.draw_row_overlay(context, index, head, 24.0)?;
        let count = windows.to_string();
        let count_width = context.measure_text(&count, TextStyle::Caption).width;
        let count_box = LogicalRect {
            left: head.right - 8.0 - count_width,
            right: head.right - 8.0,
            ..head
        };
        context.draw_text(
            &count,
            TextStyle::Caption,
            count_box,
            palette.text_tertiary,
            TextAlignment::Leading,
        )?;
        let mut right = count_box.left - 8.0;
        if *attention {
            let note = self.catalog.text(WANTS_YOU);
            let width = context.measure_text(note, TextStyle::Caption).width;
            let note_box = LogicalRect {
                left: right - width,
                right,
                ..head
            };
            context.draw_text(
                note,
                TextStyle::Caption,
                note_box,
                palette.accent,
                TextAlignment::Leading,
            )?;
            right = note_box.left - 8.0;
        }
        right = self.draw_row_words(context, palette, index, head, right)?;
        let name_box = LogicalRect {
            left: head.left + 8.0 + 24.0 + 12.0,
            right: right.max(head.left + 44.0),
            ..head
        };
        context.draw_text(
            name,
            TextStyle::Body,
            name_box,
            palette.text_primary,
            TextAlignment::Leading,
        )
    }

    /// A row's icon, one pixel to one pixel: the first of `icons` the device
    /// holds; else its plate while the first that may still come is on its
    /// way, which the surface's spinner turns above; else its initial on the
    /// plate.
    pub(super) fn draw_icon(
        &self,
        context: &mut RenderContext<'_>,
        palette: &Palette,
        icons: &[Option<&IconOf>],
        initial: char,
        head: LogicalRect,
        side: f32,
    ) -> Result<(), RenderError> {
        let middle = (head.top + head.bottom) / 2.0;
        let bounds = LogicalRect {
            left: head.left + 8.0,
            top: middle - side / 2.0,
            right: head.left + 8.0 + side,
            bottom: middle + side / 2.0,
        };
        let pixels = context.dpi_scale().logical_to_physical(side).max(1) as u32;
        // Each icon's own key first, then the earlier image a redrawn window's
        // icon is still shown by.
        let keys: Vec<u64> = icons.iter().flatten().flat_map(|of| drawn_keys(of, pixels)).collect();
        for key in &keys {
            if context.draw_image(*key, bounds, 1.0)? {
                return Ok(());
            }
        }
        let coming = keys.iter().copied().find(|key| !context.image_failed(*key));
        if coming.is_some_and(|key| waits_for(context, key, bounds)) {
            return context.fill_shape(
                &self.plate(bounds, (side * 0.22).round()),
                Fill::Solid(palette.surface_control),
            );
        }
        self.draw_initial(context, palette, initial, bounds)
    }

    /// `initial` on an icon plate in `bounds`, for an icon that will not come.
    pub(super) fn draw_initial(
        &self,
        context: &mut RenderContext<'_>,
        palette: &Palette,
        initial: char,
        bounds: LogicalRect,
    ) -> Result<(), RenderError> {
        context.fill_shape(
            &self.plate(bounds, (bounds.width() * 0.22).round()),
            Fill::Solid(palette.surface_control),
        )?;
        let style = if bounds.width() >= 32.0 {
            TextStyle::BodyStrong
        } else {
            TextStyle::CaptionStrong
        };
        context.draw_text(
            &initial.to_string(),
            style,
            bounds,
            palette.text_secondary,
            TextAlignment::Center,
        )
    }
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::super::flyout::{FlyoutKind, WindowFlyout};
    use super::super::rows::FlyoutRow;
    use crate::config::BarStyle;
    use crate::locale::Catalog;
    use crate::render::DpiScale;
    use crate::ui::start::{IconOf, icon_key};

    #[test]
    fn the_card_and_capture_rows_ask_for_the_icons_they_draw() {
        let of = IconOf::App("Contoso.Notes".to_owned());
        let member = FlyoutRow::Member {
            icon: Some(of.clone()),
            initial: 'N',
            title: "Notes".to_owned(),
            open: true,
            note: None,
        };
        let check = FlyoutRow::Check {
            id: 1,
            icon: Some(of.clone()),
            initial: 'N',
            title: "Notes".to_owned(),
            ticked: false,
            reason: None,
        };
        let scale = DpiScale::from_dots_per_inch(96);
        for (kind, row) in [(FlyoutKind::HiveCard, member), (FlyoutKind::Capture, check)] {
            let flyout = WindowFlyout::new(kind, vec![row], BarStyle::Premium, None, Catalog::english());
            let keys: Vec<u64> = flyout.wanted_icons(scale).iter().map(|request| request.key).collect();
            assert_eq!(keys, [icon_key(&of, 16)], "{kind:?}");
        }
    }

    #[test]
    fn a_surface_shows_the_own_icon_of_the_windows_its_rows_carry_and_no_other() {
        let window = |bits, revision| IconOf::Window { bits, process_id: 7, revision, earlier: Box::default() };
        let row = |of| FlyoutRow::Window {
            id: 5,
            own_icon: Some(of),
            icon: Some(IconOf::App("Contoso.Notes".to_owned())),
            initial: 'N',
            title: "Notes".to_owned(),
            active: false,
            hung: false,
            closable: true,
            badge: Default::default(),
            card: Default::default(),
        };
        let member = FlyoutRow::Member { icon: Some(window(9, 0)), initial: 'N', title: "Notes".to_owned(), open: true, note: None };
        let shown = |rows| WindowFlyout::new(FlyoutKind::Picker, rows, BarStyle::Premium, None, Catalog::english()).shows_window_icon(5);
        assert!(shown(vec![row(window(5, 3))]), "a window row's own icon");
        assert!(!shown(vec![row(window(6, 3))]), "another window's");
        assert!(!shown(vec![FlyoutRow::NewWindow { slot: 1 }, member.clone()]), "a member of another window");
        let check = FlyoutRow::Check { id: 5, icon: Some(window(5, 0)), initial: 'N', title: "Notes".to_owned(), ticked: false, reason: None };
        assert!(shown(vec![check]), "a capture row's");
        let app = FlyoutRow::Member { icon: Some(IconOf::App("x".to_owned())), initial: 'N', title: "N".to_owned(), open: true, note: None };
        assert!(!shown(vec![app]), "an app's icon is no window's");
    }
}
