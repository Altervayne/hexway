//! The Start button's own picture, in place of the logo: an icon centred where
//! the logo sits with the corridor line under it, or, in a compact container,
//! a picture filling the container's shape with the line on a halo. The line
//! stays horizontal on every edge. While Start is open, a compact container
//! takes the open look the logo would. A picture the device does not hold,
//! or whose file is gone, leaves the logo.

// -- Crate Imports --
use crate::config::{StartButtonLook, StartButtonMode, TileIcon};
use crate::render::theme::Palette;
use crate::render::{
    DpiScale, Error as RenderError, Fill, GlyphFinish, LogicalPoint, LogicalRect, RenderContext,
    Shape, ShapeAxis, TextStyle,
};
use crate::ui::bar::{BarSpec, DOCK_GROWN, Density, Orientation, dock_tile_shape};
use crate::ui::glyphs::glyph_tokens::glyph_for_token;
use crate::ui::start::{IconRequest, PictureFit, picture_request};

/// The corridor line under an icon.
const UNDERLINE_WIDTH: f32 = 16.0;
const UNDERLINE_HEIGHT: f32 = 2.0;
/// The halo the line sits on over a fill, and its strength over the base.
const HALO_WIDTH: f32 = 20.0;
const HALO_HEIGHT: f32 = 6.0;
const HALO_ALPHA: f32 = 0.72;
/// The accent inside a filled container while Start is open.
const OPEN_STROKE: f32 = 2.0;

/// What the Start button shows in place of the logo.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct StartPicture {
    pub icon: TileIcon,
    /// It fills a compact container rather than sitting where the logo is.
    pub fill: bool,
    /// Where a fill centres, in percent, and how far it zooms.
    pub focus: (u16, u16),
    pub zoom: u16,
    pub underline: bool,
}

impl StartPicture {
    /// What `look` shows instead of the logo; none for the logo.
    pub fn of(look: &StartButtonLook) -> Option<StartPicture> {
        Some(StartPicture {
            icon: look.shown_icon()?.clone(),
            fill: look.mode == StartButtonMode::Fill,
            focus: look.focus,
            zoom: look.zoom,
            underline: look.underline,
        })
    }

    /// Whether it fills the element: a fill in a compact container only.
    fn fills(&self, compact: bool) -> bool {
        self.fill && compact && matches!(self.icon, TileIcon::Image(_))
    }

    /// The decoded picture the element at `bounds` draws at `scale`, `grown`
    /// times as large as those say, if it draws one.
    pub(in crate::ui) fn request(
        &self,
        spec: &BarSpec,
        (bounds, compact): (LogicalRect, bool),
        (scale, grown): (DpiScale, f32),
    ) -> Option<IconRequest> {
        let TileIcon::Image(name) = &self.icon else {
            return None;
        };
        Some(if self.fills(compact) {
            let fit = PictureFit::Cover {
                focus: self.focus,
                zoom: self.zoom,
            };
            picture_request(name, fit, (bounds.width() * grown, bounds.height() * grown), scale)
        } else {
            let (side, _) = icon_metrics(spec);
            picture_request(name, PictureFit::Contain, (side * grown, side * grown), scale)
        })
    }
}

/// The key of the image `picture` draws in `bounds`, which are `grown` times as
/// large as at rest: its own size at rest, and while grown the largest it
/// comes in, once that is here.
fn image_key(
    context: &RenderContext<'_>,
    (spec, picture): (&BarSpec, &StartPicture),
    (bounds, compact): (LogicalRect, bool),
    grown: f32,
) -> Option<u64> {
    let rest = LogicalRect { left: 0.0, top: 0.0, right: bounds.width() / grown, bottom: bounds.height() / grown };
    let sized = |times: f32| picture.request(spec, (rest, compact), (context.dpi_scale(), times)).map(|request| request.key);
    let largest = || sized(DOCK_GROWN / rest.right).filter(|key| context.holds_image(*key));
    let largest = if grown == 1.0 { None } else { largest() };
    largest.or_else(|| sized(1.0)).filter(|key| context.holds_image(*key))
}

/// The icon's side and the gap above the line: 24 and 4 where the element
/// is at least 32 across, else 20 and 2.
fn icon_metrics(spec: &BarSpec) -> (f32, f32) {
    let roomy = spec.orientation() == Orientation::Vertical
        || spec.density() == Density::Comfortable
        || (!spec.is_islands() && spec.density() == Density::Compact);
    if roomy { (24.0, 4.0) } else { (20.0, 2.0) }
}

/// Draw `picture` for the element at `bounds`, `grown` times as large as at
/// rest, whose logo centres on `center`, Start `open` or not. Returns false,
/// drawing nothing, when the logo should show.
pub(in crate::ui) fn draw_start_picture(
    context: &mut RenderContext<'_>,
    (spec, palette): (&BarSpec, &Palette),
    picture: &StartPicture,
    ((bounds, grown), compact, open): ((LogicalRect, f32), bool, bool),
    center: LogicalPoint,
) -> Result<bool, RenderError> {
    let image = image_key(context, (spec, picture), (bounds, compact), grown);
    let shown = match &picture.icon {
        TileIcon::Image(_) => image.is_some(),
        TileIcon::Glyph(token) => glyph_for_token(token).is_some(),
        TileIcon::Letters(_) => true,
    };
    if !shown {
        return Ok(false);
    }
    let fills = picture.fills(compact);
    if open && compact && !fills && !spec.is_dock() {
        let shape = container(spec, bounds);
        context.fill_shape(&shape, Fill::Solid(palette.accent_open))?;
        context.outline_shape(&shape, palette.accent)?;
    }
    let (side, gap) = icon_metrics(spec);
    let (side, gap) = (side * grown, gap * grown);
    let stack = if picture.underline {
        side + gap + UNDERLINE_HEIGHT
    } else {
        side
    };
    let top = center.y - stack / 2.0;
    let line_top = top + side + gap;
    if fills {
        let shape = container(spec, bounds);
        let filled = match image {
            Some(key) if grown == 1.0 => context.fill_shape_with_image(&shape, key, 1.0)?,
            Some(key) => context.fill_shape_with_image_stretched(&shape, key, 1.0)?,
            None => false,
        };
        if filled && open && !spec.is_dock() {
            context.stroke_shape(&shape, OPEN_STROKE, palette.accent)?;
        }
        if filled && picture.underline {
            let halo = centred(center.x, line_top + UNDERLINE_HEIGHT / 2.0, HALO_WIDTH, HALO_HEIGHT);
            let halo = Shape::RoundedRect {
                bounds: halo,
                radius: HALO_HEIGHT / 2.0,
            };
            context.fill_shape(&halo, Fill::Solid(palette.surface_base.with_alpha(HALO_ALPHA)))?;
            draw_underline(context, palette, center.x, line_top)?;
        }
        return Ok(filled);
    }
    let icon_box = LogicalRect {
        left: center.x - side / 2.0,
        top,
        right: center.x + side / 2.0,
        bottom: top + side,
    };
    let drawn = match &picture.icon {
        TileIcon::Image(_) => match image {
            Some(key) if grown == 1.0 => context.draw_image(key, icon_box, 1.0)?,
            Some(key) => context.draw_image_stretched(key, icon_box, 1.0)?,
            None => false,
        },
        TileIcon::Glyph(token) => match glyph_for_token(token) {
            Some(glyph) => {
                let finish = if spec.is_console() {
                    GlyphFinish::Square
                } else {
                    GlyphFinish::Round
                };
                context.stroke_glyph(glyph, icon_box, palette.text_primary, finish)?;
                true
            }
            None => false,
        },
        TileIcon::Letters(letters) => {
            context.draw_text_grown(letters, TextStyle::BodyStrong, (icon_box, grown), palette.text_primary)?;
            true
        }
    };
    if drawn && picture.underline {
        draw_underline(context, palette, center.x, line_top)?;
    }
    Ok(drawn)
}

/// The corridor line, a flat hexagon bar in the accent, centred on `x`.
fn draw_underline(
    context: &mut RenderContext<'_>,
    palette: &Palette,
    x: f32,
    top: f32,
) -> Result<(), RenderError> {
    let line = Shape::Hexagon {
        bounds: LogicalRect {
            left: x - UNDERLINE_WIDTH / 2.0,
            top,
            right: x + UNDERLINE_WIDTH / 2.0,
            bottom: top + UNDERLINE_HEIGHT,
        },
        point_depth: 1.0,
        axis: ShapeAxis::Horizontal,
    };
    context.fill_shape(&line, Fill::Solid(palette.accent))
}

/// The compact container's shape over the element: the docked plate, the
/// hexagon island, the round island inside its inset, or the dock's tile.
pub(in crate::ui) fn container(spec: &BarSpec, bounds: LogicalRect) -> Shape {
    if spec.is_dock() {
        return dock_tile_shape(bounds, spec.is_console());
    }
    let vertical = spec.orientation() == Orientation::Vertical;
    match (spec.is_islands(), spec.hexagon_start(), spec.is_console()) {
        (true, true, _) => Shape::Hexagon {
            bounds,
            point_depth: 10.0,
            axis: if vertical {
                ShapeAxis::Vertical
            } else {
                ShapeAxis::Horizontal
            },
        },
        (true, false, _) => Shape::RoundedRect { bounds, radius: 10.0 },
        (false, _, true) => Shape::Chamfer { bounds, cut: 4.0 },
        (false, _, false) => Shape::RoundedRect { bounds, radius: 6.0 },
    }
}

fn centred(x: f32, y: f32, width: f32, height: f32) -> LogicalRect {
    LogicalRect {
        left: x - width / 2.0,
        top: y - height / 2.0,
        right: x + width / 2.0,
        bottom: y + height / 2.0,
    }
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::{StartPicture, icon_metrics};
    use crate::config::{
        BarForm, BarLineup, BarStyle, BarWidth, Details, DockEdge, StartButtonLook,
        StartButtonMode, TileIcon,
    };
    use crate::render::{DpiScale, LogicalRect};
    use crate::ui::bar::BarSpec;

    fn spec(edge: DockEdge, form: BarForm, thickness: f32) -> BarSpec {
        BarSpec {
            part: crate::config::BarPart::Whole,
            edge,
            form,
            aesthetic: BarStyle::Premium,
            thickness,
            vertical_width: BarWidth::Slim,
            details: Details::default(),
            clock_seconds: false,
            lineup: BarLineup::default(),
            media_titles: true,
            status_icons: crate::config::StatusIcons::ALL,
            alignment: crate::config::BarAlignment::Left,
            media_place: crate::config::MediaPlace::BarEnd,
            centred_media_place: crate::config::CentredMediaPlace::Left,
            start_search: crate::config::StartButtonSearch::WhenRoom,
            show_desktop: true,
            reserved_middle: false,
            language_pair: false,
        }
    }

    fn look(mode: StartButtonMode) -> StartButtonLook {
        StartButtonLook {
            mode,
            icon: Some(TileIcon::Image("9f3c0a17e2b4d861.png".to_owned())),
            focus: (50, 50),
            zoom: 100,
            underline: true,
            search: crate::config::StartButtonSearch::WhenRoom,
        }
    }

    #[test]
    fn the_icon_is_24_where_the_element_is_32_across_and_20_below() {
        let roomy = [
            spec(DockEdge::Bottom, BarForm::Docked, 48.0),
            spec(DockEdge::Bottom, BarForm::Docked, 40.0),
            spec(DockEdge::Top, BarForm::Islands, 48.0),
            spec(DockEdge::Left, BarForm::Islands, 48.0),
            spec(DockEdge::Right, BarForm::Docked, 32.0),
        ];
        for spec in roomy {
            assert_eq!(icon_metrics(&spec), (24.0, 4.0), "{spec:?}");
        }
        let tight = [
            spec(DockEdge::Bottom, BarForm::Docked, 32.0),
            spec(DockEdge::Bottom, BarForm::Islands, 40.0),
            spec(DockEdge::Top, BarForm::Islands, 32.0),
        ];
        for spec in tight {
            assert_eq!(icon_metrics(&spec), (20.0, 2.0), "{spec:?}");
        }
    }

    #[test]
    fn the_logo_shows_no_picture_and_a_fill_fills_only_a_compact_element() {
        assert_eq!(StartPicture::of(&look(StartButtonMode::Logo)), None);
        let fill = StartPicture::of(&look(StartButtonMode::Fill)).expect("a picture");
        let bar = spec(DockEdge::Bottom, BarForm::Docked, 48.0);
        let scale = DpiScale::from_dots_per_inch(144);
        let plate = LogicalRect {
            left: 8.0,
            top: 4.0,
            right: 48.0,
            bottom: 44.0,
        };
        let filled = fill.request(&bar, (plate, true), (scale, 1.0)).expect("a request");
        assert_eq!(filled.pixels, 60);
        let field = fill.request(&bar, (plate, false), (scale, 1.0)).expect("a request");
        assert_eq!(field.pixels, 36);
        let glyph = StartPicture {
            icon: TileIcon::Glyph("star".to_owned()),
            ..fill
        };
        assert_eq!(glyph.request(&bar, (plate, true), (scale, 1.0)), None);
    }
}
