//! The person's avatar: a circle on premium and a hexagon four DIPs shorter
//! than it is wide on console, framed in `stroke_strong`, 28 DIP in the
//! controls and 40 or 56 in Start's roomier heads. It shows the Windows
//! account picture or the person's own, each decoded to cover the avatar's
//! exact box and filling its shape; or a glyph or letters on the control
//! plate; or the person glyph. A picture not on the device shows the glyph in
//! its place, so nothing moves when it arrives, and a picture of the person's
//! own that cannot be read never shows the Windows picture instead. Start's
//! head and Settings draw it alike.

// -- Crate Imports --
use crate::config::{BarStyle, TileIcon};
use crate::render::theme::Palette;
use crate::render::{
    DpiScale, Error as RenderError, Fill, GlyphFinish, LogicalRect, RenderContext, Shape, ShapeAxis,
    TextAlignment, TextStyle,
};
use crate::ui::glyphs::glyph_set;
use crate::ui::glyphs::glyph_tokens::glyph_for_token;
use crate::ui::start::{AvatarPicture, IconOf, IconRequest, PictureFit, icon_key, picture_request};

/// The avatar's side where it is smallest; console's hexagon is shorter.
pub const AVATAR_SIDE: f32 = 28.0;
/// How much shorter console's hexagon is than it is wide.
const CONSOLE_SHORTER: f32 = 4.0;

/// The avatar's box in `style`, `side` wide, its left edge at `left`,
/// centred on `middle`.
pub(in crate::ui) fn avatar_box(style: BarStyle, side: f32, left: f32, middle: f32) -> LogicalRect {
    let height = match style {
        BarStyle::Premium => side,
        BarStyle::Console => side - CONSOLE_SHORTER,
    };
    LogicalRect {
        left,
        top: middle - height / 2.0,
        right: left + side,
        bottom: middle + height / 2.0,
    }
}

/// The decoded picture `picture` draws in `style`, `side` wide, at `scale`,
/// if it draws one.
pub(in crate::ui) fn avatar_request(
    picture: &AvatarPicture,
    (style, side): (BarStyle, f32),
    scale: DpiScale,
) -> Option<IconRequest> {
    let size = avatar_box(style, side, 0.0, 0.0);
    let size = (size.width(), size.height());
    match picture {
        AvatarPicture::Windows { generation } => {
            let width = scale.logical_to_physical(size.0).max(1) as u32;
            let height = scale.logical_to_physical(size.1).max(1) as u32;
            let of = IconOf::AccountPicture {
                width,
                height,
                generation: *generation,
            };
            Some(IconRequest {
                key: icon_key(&of, width),
                of,
                pixels: width,
            })
        }
        AvatarPicture::Own(own) => match &own.icon {
            TileIcon::Image(name) => {
                let fit = PictureFit::Cover {
                    focus: own.focus,
                    zoom: own.zoom,
                };
                Some(picture_request(name, fit, size, scale))
            }
            _ => None,
        },
        AvatarPicture::Glyph => None,
    }
}

/// The letters' style: the text grows with the avatar.
fn letters_style(side: f32) -> TextStyle {
    if side > 48.0 {
        TextStyle::NameStacked
    } else if side > 32.0 {
        TextStyle::BodyStrong
    } else {
        TextStyle::CaptionStrong
    }
}

/// Draw `picture` in the avatar's box at `bounds`, whose width is the
/// avatar's side. Returns whether a picture of the person's own could not be read.
pub(in crate::ui) fn draw_avatar(
    context: &mut RenderContext<'_>,
    palette: &Palette,
    (style, finish): (BarStyle, GlyphFinish),
    picture: &AvatarPicture,
    bounds: LogicalRect,
) -> Result<bool, RenderError> {
    let side = bounds.width();
    let shape = match style {
        BarStyle::Premium => Shape::RoundedRect {
            bounds,
            radius: side / 2.0,
        },
        BarStyle::Console => Shape::Hexagon {
            bounds,
            point_depth: side / 4.0,
            axis: ShapeAxis::Horizontal,
        },
    };
    let mut missing = false;
    if let Some(request) = avatar_request(picture, (style, side), context.dpi_scale()) {
        if context.fill_shape_with_image(&shape, request.key, 1.0)? {
            if style == BarStyle::Console {
                context.outline_shape(&shape, palette.stroke_strong)?;
            }
            return Ok(false);
        }
        missing = matches!(picture, AvatarPicture::Own(_)) && context.image_failed(request.key);
    }
    context.fill_shape(&shape, Fill::Solid(palette.surface_control))?;
    if style == BarStyle::Console {
        context.outline_shape(&shape, palette.stroke_strong)?;
    }
    let middle = (bounds.top + bounds.bottom) / 2.0;
    if let AvatarPicture::Own(own) = picture {
        if let TileIcon::Letters(letters) = &own.icon {
            let text = LogicalRect {
                top: middle - 12.0,
                bottom: middle + 12.0,
                ..bounds
            };
            context.draw_text(letters, letters_style(side), text, palette.text_primary, TextAlignment::Center)?;
            return Ok(missing);
        }
    }
    let glyph = match picture {
        AvatarPicture::Own(own) => match &own.icon {
            TileIcon::Glyph(token) => glyph_for_token(token).unwrap_or(&glyph_set::PERSON),
            _ => &glyph_set::PERSON,
        },
        _ => &glyph_set::PERSON,
    };
    // A glyph four sevenths of the avatar's side: 16 in the 28 one.
    let glyph_side = (side * 4.0 / 7.0).round();
    let center = (bounds.left + bounds.right) / 2.0;
    let glyph_box = LogicalRect {
        left: center - glyph_side / 2.0,
        top: middle - glyph_side / 2.0,
        right: center + glyph_side / 2.0,
        bottom: middle + glyph_side / 2.0,
    };
    context.stroke_glyph(glyph, glyph_box, palette.text_secondary, finish)?;
    Ok(missing)
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::{AVATAR_SIDE, avatar_box, avatar_request, letters_style};
    use crate::config::BarStyle;
    use crate::render::{DpiScale, TextStyle};
    use crate::ui::start::AvatarPicture;

    #[test]
    fn the_box_is_the_side_wide_and_console_four_shorter_around_the_same_middle() {
        for side in [28.0, 40.0, 56.0] {
            let premium = avatar_box(BarStyle::Premium, side, 10.0, 100.0);
            let console = avatar_box(BarStyle::Console, side, 10.0, 100.0);
            assert_eq!((premium.width(), premium.height()), (side, side));
            assert_eq!((console.width(), console.height()), (side, side - 4.0));
            assert_eq!(premium.top + premium.bottom, console.top + console.bottom);
        }
        let today = avatar_box(BarStyle::Console, AVATAR_SIDE, 0.0, 0.0);
        assert_eq!((today.width(), today.height()), (28.0, 24.0));
    }

    #[test]
    fn the_windows_picture_is_decoded_at_the_box_size_of_each_side() {
        let scale = DpiScale::from_dots_per_inch(96);
        let picture = AvatarPicture::Windows { generation: 3 };
        let pixels = |style, side| avatar_request(&picture, (style, side), scale).map(|request| request.pixels);
        assert_eq!(pixels(BarStyle::Premium, 28.0), Some(28));
        assert_eq!(pixels(BarStyle::Premium, 40.0), Some(40));
        assert_eq!(pixels(BarStyle::Console, 56.0), Some(56));
        let keys: Vec<_> = [28.0, 40.0, 56.0]
            .map(|side| avatar_request(&picture, (BarStyle::Premium, side), scale).map(|request| request.key))
            .into();
        assert!(keys[0] != keys[1] && keys[1] != keys[2], "each size is its own decode");
    }

    #[test]
    fn letters_grow_with_the_avatar() {
        assert_eq!(letters_style(28.0), TextStyle::CaptionStrong);
        assert_eq!(letters_style(40.0), TextStyle::BodyStrong);
        assert_eq!(letters_style(56.0), TextStyle::NameStacked);
    }
}
