//! A window button's icon box: the app's icon one pixel to one pixel, its
//! plate alone while the icon is on its way (the bar's spinner turns above
//! it), its initial on the plate when none will come, or, for one of
//! Hexway's own windows, its drawn logo (a module's, or Hexway's) on no
//! plate, whatever icon the program's resource holds.

// -- Crate Imports --
use super::WindowSlot;
use crate::render::theme::Palette;
use crate::render::{
    Color, Error as RenderError, Fill, GlyphFinish, LogicalRect, RenderContext, Shape,
    TextStyle,
};
use crate::ui::glyphs::{draw_module_logo, draw_own_logo, waits_for};
use crate::ui::start::{TileGlyph, icon_key};

/// The icon one pixel to one pixel, its plate while it is on its way, or the
/// app's initial on the plate.
pub(super) fn draw_icon_box(
    context: &mut RenderContext<'_>,
    slot: &WindowSlot,
    bounds: LogicalRect,
    opacity: f32,
    palette: &Palette,
) -> Result<(), RenderError> {
    if slot.own {
        return match slot.own_logo {
            Some(logo) => draw_module_logo(context, bounds, logo, &palette.logo, opacity),
            None => draw_own_logo(context, bounds, &palette.logo, opacity),
        };
    }
    let mut waiting = false;
    if let Some(of) = &slot.icon {
        let pixels = context
            .dpi_scale()
            .logical_to_physical(bounds.width())
            .max(1) as u32;
        let key = icon_key(of, pixels);
        if context.draw_image(key, bounds, opacity)? {
            return Ok(());
        }
        waiting = waits_for(context, key, bounds);
    }
    let dim = |color: Color| color.with_alpha(color.alpha * opacity);
    let plate = Shape::RoundedRect {
        bounds,
        radius: (bounds.width() * 0.22).round(),
    };
    context.fill_shape(&plate, Fill::Solid(dim(palette.surface_control)))?;
    if waiting {
        return Ok(());
    }
    draw_stand_in(context, slot, (bounds, 1.0), (TextStyle::CaptionStrong, dim(palette.text_secondary)))
}

/// What stands for an app with no icon: the glyph or letters the person chose,
/// else its initial, in `bounds`, `grown` times as large as at rest, in `style`
/// and `ink`.
pub(in crate::ui::bar) fn draw_stand_in(
    context: &mut RenderContext<'_>,
    slot: &WindowSlot,
    (bounds, grown): (LogicalRect, f32),
    (style, ink): (TextStyle, Color),
) -> Result<(), RenderError> {
    let text = match slot.face.map(|face| face.0) {
        Some(TileGlyph::Glyph(glyph)) => {
            let inset = (bounds.width() * 0.2).round();
            let glyph_box = LogicalRect {
                left: bounds.left + inset,
                top: bounds.top + inset,
                right: bounds.right - inset,
                bottom: bounds.bottom - inset,
            };
            return context.stroke_glyph(glyph, glyph_box, ink, GlyphFinish::Round);
        }
        Some(TileGlyph::Pair(first, second)) => format!("{first}{second}"),
        Some(TileGlyph::Letter(letter)) => letter.to_string(),
        None => slot.initial.to_string(),
    };
    context.draw_text_grown(&text, style, (bounds, grown), ink)
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::draw_icon_box;
    use crate::render::theme::Palette;
    use crate::render::{LogicalRect, RenderDevice};
    use crate::ui::bar::window_list_pointer_tests::slot;
    use crate::ui::glyphs::{draw_module_logo, draw_own_logo};
    use crate::ui::{IconOf, ModuleLogo, WindowSlot};

    const BOX: LogicalRect = LogicalRect { left: 8.0, top: 8.0, right: 28.0, bottom: 28.0 };

    fn own(own_logo: Option<ModuleLogo>) -> WindowSlot {
        let icon = Some(IconOf::App("Contoso.App".to_owned()));
        WindowSlot { own: true, own_logo, icon, ..slot(1, "a") }
    }

    #[test]
    fn an_own_button_draws_its_logo_whatever_icon_it_carries() {
        let device = RenderDevice::new().expect("a render device");
        let palette = Palette::CORRIDOR;
        let pixels = |paint: &dyn Fn(&mut crate::render::RenderContext<'_>) -> Result<(), crate::render::Error>| {
            device.draw_pixels(36, 96, |context| paint(context)).expect("drawn").bytes().to_vec()
        };
        let hexway = pixels(&|context| draw_own_logo(context, BOX, &palette.logo, 1.0));
        assert!(pixels(&|context| draw_icon_box(context, &own(None), BOX, 1.0, &palette)) == hexway, "Hexway's logo with none");
        let mut seen = vec![hexway];
        for logo in [ModuleLogo::Hexsnap, ModuleLogo::Hexpick, ModuleLogo::Hexspan, ModuleLogo::Hexboard] {
            let drawn = pixels(&|context| draw_icon_box(context, &own(Some(logo)), BOX, 1.0, &palette));
            assert!(drawn == pixels(&|context| draw_module_logo(context, BOX, logo, &palette.logo, 1.0)), "{logo:?}");
            assert!(!seen.contains(&drawn), "{logo:?} differs from the others");
            seen.push(drawn);
        }
    }
}
