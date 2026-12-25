//! The icon box and the small things drawn from it: an app's initial or a
//! glyph on a plate, and the empty page.

// -- Crate Imports --
use crate::render::theme::Palette;
use crate::render::{
    Color, Error as RenderError, Fill, LogicalRect, RenderContext, Shape, ShapeAxis, TextAlignment,
    TextStyle,
};
use crate::ui::ModuleLogo;
use crate::ui::glyphs::{draw_listed_glyph, draw_logo, draw_module_logo, logo_stands_alone, waits_for};
use crate::ui::start::icons::{IconOf, icon_key};
use crate::ui::start::start_copy::{ALL_APPS, EDIT, EMPTY_PAGE, EMPTY_PAGE_HINT};
use crate::ui::start::tiles::TileGlyph;
use crate::ui::start::{Start, Target};

impl Start {
    /// An installed app's icon box: its module's logo when the app is a
    /// module's own program, else `draw_icon`.
    pub(super) fn draw_app_icon(
        &self,
        context: &mut RenderContext<'_>,
        palette: &Palette,
        (glyph, module): (TileGlyph, Option<ModuleLogo>),
        (bounds, alpha): (LogicalRect, f32),
        icon: Option<&IconOf>,
    ) -> Result<(), RenderError> {
        match module {
            Some(logo) => draw_module_logo(context, bounds, logo, &palette.logo, alpha),
            None => self.draw_icon(context, palette, glyph, bounds, alpha, icon),
        }
    }

    /// The icon box: the icon itself, one pixel to one pixel, once the device
    /// holds it; its plate alone while it is on its way, which the window's
    /// spinner turns above; an app's initial or a glyph on a plate when it
    /// has none, or none will come. In a box under 16 DIP, such as a small
    /// folder's slots or an item merging, the logo stands alone at 16 DIP,
    /// its brackets its own outline, since a plate would be smaller than it.
    pub(super) fn draw_icon(
        &self,
        context: &mut RenderContext<'_>,
        palette: &Palette,
        glyph: TileGlyph,
        bounds: LogicalRect,
        alpha: f32,
        icon: Option<&IconOf>,
    ) -> Result<(), RenderError> {
        let side = bounds.width();
        let mut waiting = false;
        if let Some(of) = icon {
            let pixels = context.dpi_scale().logical_to_physical(side).max(1) as u32;
            let key = icon_key(of, pixels);
            if context.draw_image(key, bounds, alpha)? {
                return Ok(());
            }
            waiting = waits_for(context, key, bounds);
        }
        if let TileGlyph::Glyph(glyph) = glyph
            && !waiting
            && logo_stands_alone(glyph, side)
        {
            return draw_logo(context, bounds, &palette.logo, alpha);
        }
        let palette = self.plate_palette(palette, true);
        let plate = self.icon_plate(bounds);
        let dim = |color: Color| color.with_alpha(color.alpha * alpha);
        context.fill_shape(&plate, Fill::Solid(dim(palette.surface_control)))?;
        if waiting {
            return Ok(());
        }
        let style = if side >= 32.0 {
            TextStyle::BodyStrong
        } else {
            TextStyle::CaptionStrong
        };
        match glyph {
            TileGlyph::Letter(letter) => context.draw_text(
                &letter.to_string(),
                style,
                bounds,
                dim(palette.text_secondary),
                TextAlignment::Center,
            ),
            TileGlyph::Pair(first, second) => context.draw_text(
                &format!("{first}{second}"),
                style,
                bounds,
                dim(palette.text_secondary),
                TextAlignment::Center,
            ),
            TileGlyph::Glyph(glyph) => {
                let inset = (side * 0.2).round();
                let glyph_box = LogicalRect {
                    left: bounds.left + inset,
                    top: bounds.top + inset,
                    right: bounds.right - inset,
                    bottom: bounds.bottom - inset,
                };
                draw_listed_glyph(context, glyph, glyph_box, dim(palette.text_secondary), &palette.logo, self.finish())
            }
        }
    }

    /// A page with nothing on it: a hexagon outline and two lines, centred.
    pub(super) fn draw_empty_page(
        &self,
        context: &mut RenderContext<'_>,
        palette: &Palette,
        body: LogicalRect,
    ) -> Result<(), RenderError> {
        let center_x = (body.left + body.right) / 2.0;
        let top = (body.top + body.bottom) / 2.0 - 48.0;
        let hexagon = Shape::Hexagon {
            bounds: LogicalRect {
                left: center_x - 20.0,
                top,
                right: center_x + 20.0,
                bottom: top + 35.0,
            },
            point_depth: 10.0,
            axis: ShapeAxis::Horizontal,
        };
        context.outline_shape(&hexagon, palette.stroke_strong)?;
        let first = LogicalRect {
            left: body.left,
            top: top + 47.0,
            right: body.right,
            bottom: top + 67.0,
        };
        context.draw_text(
            self.text(EMPTY_PAGE),
            TextStyle::Body,
            first,
            palette.text_secondary,
            TextAlignment::Center,
        )?;
        let second = LogicalRect {
            top: first.bottom + 4.0,
            bottom: first.bottom + 20.0,
            ..first
        };
        context.draw_text(
            self.text(EMPTY_PAGE_HINT),
            TextStyle::Caption,
            second,
            palette.text_tertiary,
            TextAlignment::Center,
        )?;
        for (bounds, target) in self.empty_page_buttons(body) {
            let label = match target {
                Target::EmptyAllApps => self.text(ALL_APPS),
                _ => self.text(EDIT),
            };
            self.control_plate(
                context,
                palette,
                target,
                bounds,
                Some(palette.plate_rest),
                false,
            )?;
            let text = self.styled(label);
            context.draw_text(
                &text,
                TextStyle::Caption,
                bounds,
                palette.text_primary,
                TextAlignment::Center,
            )?;
        }
        Ok(())
    }

    /// The empty page's buttons, 8 below its lines: All apps, and Edit out of
    /// edit mode.
    pub(super) fn empty_page_buttons(&self, body: LogicalRect) -> Vec<(LogicalRect, Target)> {
        let center_x = ((body.left + body.right) / 2.0).round();
        let top = (body.top + body.bottom) / 2.0 - 48.0 + 95.0;
        let button = |left: f32, width: f32| LogicalRect {
            left,
            top,
            right: left + width,
            bottom: top + 28.0,
        };
        if self.arrange.editing {
            return vec![(button(center_x - 40.0, 80.0), Target::EmptyAllApps)];
        }
        vec![
            (button(center_x - 84.0, 80.0), Target::EmptyAllApps),
            (button(center_x + 4.0, 80.0), Target::EmptyEdit),
        ]
    }
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use crate::locale::Catalog;
    use crate::render::theme::Palette;
    use crate::render::{Error as RenderError, Fill, Glyph, LogicalRect, RenderContext, RenderDevice};
    use crate::ui::ModuleLogo;
    use crate::ui::glyphs::{LOGO, draw_listed_glyph, draw_logo, draw_module_logo, glyph_set};
    use crate::ui::start::Start;
    use crate::ui::start::group_layout::group_layout;
    use crate::ui::start::tiles::{TileGlyph, merging_icon_side};

    /// The pixels `paint` draws at `dpi` into a 48 DIP square, the box `side`
    /// DIP square at 8, 8.
    fn drawn(
        device: &RenderDevice,
        dpi: u32,
        side: f32,
        paint: impl FnOnce(&mut RenderContext<'_>, LogicalRect) -> Result<(), RenderError>,
    ) -> Vec<u8> {
        let bounds = LogicalRect { left: 8.0, top: 8.0, right: 8.0 + side, bottom: 8.0 + side };
        device.draw_pixels(48 * dpi / 96, dpi, |context| paint(context, bounds)).expect("drawn").bytes().to_vec()
    }

    /// `bounds` grown about its centre to `side`.
    fn grown(bounds: LogicalRect, side: f32) -> LogicalRect {
        let (x, y) = ((bounds.left + bounds.right) / 2.0, (bounds.top + bounds.bottom) / 2.0);
        LogicalRect { left: x - side / 2.0, top: y - side / 2.0, right: x + side / 2.0, bottom: y + side / 2.0 }
    }

    #[test]
    fn a_module_program_draws_its_logo_in_the_icon_box_and_any_other_app_its_own_face() {
        let device = RenderDevice::new().expect("a render device");
        let start = Start::new(Catalog::english());
        let palette = Palette::CORRIDOR;
        let glyph = TileGlyph::Letter('H');
        for dpi in [96, 144] {
            let side = 24.0;
            let marked = drawn(&device, dpi, side, |context, bounds| {
                start.draw_app_icon(context, &palette, (glyph, Some(ModuleLogo::Hexpick)), (bounds, 1.0), None)
            });
            let logo = drawn(&device, dpi, side, |context, bounds| draw_module_logo(context, bounds, ModuleLogo::Hexpick, &palette.logo, 1.0));
            assert!(marked == logo, "the logo at {dpi}");
            let plain = drawn(&device, dpi, side, |context, bounds| start.draw_app_icon(context, &palette, (glyph, None), (bounds, 1.0), None));
            let face = drawn(&device, dpi, side, |context, bounds| start.draw_icon(context, &palette, glyph, bounds, 1.0, None));
            assert!(plain == face && plain != logo, "an unmarked app keeps its face at {dpi}");
        }
    }

    #[test]
    fn in_a_small_folder_slot_and_merging_the_logo_stands_alone_at_16_and_other_icons_keep_their_plates() {
        let device = RenderDevice::new().expect("a render device");
        let start = Start::new(Catalog::english());
        let palette = Palette::CORRIDOR;
        let slot = group_layout(1, 1).slots[0].side;
        let merging = merging_icon_side((1, 1));
        assert_eq!((slot, merging), (14.0, 12.0), "the boxes under 16 DIP");
        let other = &glyph_set::SEARCH;
        for dpi in [96, 120, 144, 168] {
            for side in [slot, merging] {
                let icon = |glyph: &'static Glyph| {
                    drawn(&device, dpi, side, |context, bounds| {
                        start.draw_icon(context, &palette, TileGlyph::Glyph(glyph), bounds, 1.0, None)
                    })
                };
                let alone = drawn(&device, dpi, side, |context, bounds| draw_logo(context, grown(bounds, 16.0), &palette.logo, 1.0));
                assert!(icon(&LOGO) == alone, "the logo alone at 16, {side} DIP at {dpi}");
                let on_plate = drawn(&device, dpi, side, |context, bounds| {
                    context.fill_shape(&start.icon_plate(bounds), Fill::Solid(palette.surface_control))?;
                    let inset = (side * 0.2).round();
                    let glyph_box = LogicalRect {
                        left: bounds.left + inset,
                        top: bounds.top + inset,
                        right: bounds.right - inset,
                        bottom: bounds.bottom - inset,
                    };
                    draw_listed_glyph(context, other, glyph_box, palette.text_secondary, &palette.logo, start.finish())
                });
                assert!(icon(other) == on_plate, "another glyph keeps its plate, {side} DIP at {dpi}");
            }
            // At 24 DIP the logo keeps its plate, the logo 16 DIP on it.
            let with_plate = drawn(&device, dpi, 24.0, |context, bounds| {
                context.fill_shape(&start.icon_plate(bounds), Fill::Solid(palette.surface_control))?;
                draw_logo(context, grown(bounds, 16.0), &palette.logo, 1.0)
            });
            let logo = drawn(&device, dpi, 24.0, |context, bounds| {
                start.draw_icon(context, &palette, TileGlyph::Glyph(&LOGO), bounds, 1.0, None)
            });
            assert!(logo == with_plate, "a Small tile's face keeps its plate at {dpi}");
        }
    }
}
