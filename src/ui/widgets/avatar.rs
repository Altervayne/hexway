//! The person's avatar: 28 DIP, a circle on premium and a 28 x 24 hexagon
//! on console, framed in `stroke_strong`. It shows the Windows account
//! picture or the person's own, each decoded to cover the avatar's exact box
//! and filling its shape; or a glyph or letters on the control plate; or the
//! person glyph. A picture not on the device shows the glyph in its place, so
//! nothing moves when it arrives, and a picture of the person's own that
//! cannot be read never shows the Windows picture instead. Start's footer and
//! Settings draw it alike.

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

/// The avatar's side; console's hexagon is shorter.
pub const AVATAR_SIDE: f32 = 28.0;
const CONSOLE_HEIGHT: f32 = 24.0;
const POINT_DEPTH: f32 = 7.0;

/// The avatar's box in `style`, its left edge at `left`, centred on `middle`.
pub(in crate::ui) fn avatar_box(style: BarStyle, left: f32, middle: f32) -> LogicalRect {
    let height = match style {
        BarStyle::Premium => AVATAR_SIDE,
        BarStyle::Console => CONSOLE_HEIGHT,
    };
    LogicalRect {
        left,
        top: middle - height / 2.0,
        right: left + AVATAR_SIDE,
        bottom: middle + height / 2.0,
    }
}

/// The decoded picture `picture` draws in `style` at `scale`, if it draws one.
pub(in crate::ui) fn avatar_request(picture: &AvatarPicture, style: BarStyle, scale: DpiScale) -> Option<IconRequest> {
    let size = avatar_box(style, 0.0, 0.0);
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

/// Draw `picture` in the avatar's box at `bounds`. Returns whether a picture
/// of the person's own could not be read.
pub(in crate::ui) fn draw_avatar(
    context: &mut RenderContext<'_>,
    palette: &Palette,
    (style, finish): (BarStyle, GlyphFinish),
    picture: &AvatarPicture,
    bounds: LogicalRect,
) -> Result<bool, RenderError> {
    let shape = match style {
        BarStyle::Premium => Shape::RoundedRect {
            bounds,
            radius: AVATAR_SIDE / 2.0,
        },
        BarStyle::Console => Shape::Hexagon {
            bounds,
            point_depth: POINT_DEPTH,
            axis: ShapeAxis::Horizontal,
        },
    };
    let mut missing = false;
    if let Some(request) = avatar_request(picture, style, context.dpi_scale()) {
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
            context.draw_text(letters, TextStyle::CaptionStrong, text, palette.text_primary, TextAlignment::Center)?;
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
    let glyph_box = LogicalRect {
        left: bounds.left + 6.0,
        top: middle - 8.0,
        right: bounds.left + 22.0,
        bottom: middle + 8.0,
    };
    context.stroke_glyph(glyph, glyph_box, palette.text_secondary, finish)?;
    Ok(missing)
}
