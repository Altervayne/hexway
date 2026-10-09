//! A tile's own look, apart from how it is drawn: a picture in its icon box
//! (contained as it is, or covering a mask), a picture filling the tile around
//! its focal point, or a glyph or letters on a plate. Each picture is decoded
//! once at the exact pixel size of the box it fills, crop included, so it is
//! never scaled at draw time; the key it is kept under names the picture, the
//! size and the crop, and the view asks for every key it draws.

// -- Crate Imports --
use super::icons::{IconOf, IconRequest, icon_key};
use crate::config::{IconMode, IconShape, StartTile, TileIcon, TileSize};
use crate::render::DpiScale;

/// How a picture fits the box it is decoded for, in whole numbers so it can
/// key a cache.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum PictureFit {
    /// The whole picture inside the box.
    Contain,
    /// Covering the box around a focal point (percent across and down) at a
    /// zoom (percent).
    Cover { focus: (u16, u16), zoom: u16 },
}

/// The image column of a wide tile a picture fills, and the band under a
/// filled tile's name, per size.
pub(super) const WIDE_COLUMN: f32 = 72.0;

/// The box a picture filling a tile of `size` covers, in DIPs.
pub(super) fn fill_box(size: TileSize) -> (f32, f32) {
    match size {
        TileSize::Small => (40.0, 40.0),
        TileSize::Medium => (88.0, 88.0),
        TileSize::Wide => (WIDE_COLUMN, 88.0),
        TileSize::Large => (184.0, 184.0),
    }
}

/// The icon boxes a tile of `size` draws, in DIPs.
fn icon_sides(size: TileSize) -> &'static [f32] {
    match size {
        TileSize::Small => &[24.0],
        TileSize::Medium | TileSize::Wide => &[32.0],
        TileSize::Large => &[24.0, 48.0],
    }
}

/// The picture filling `tile`, with its crop, when it is filled.
pub(super) fn filled_picture(tile: &StartTile) -> Option<(&str, PictureFit)> {
    let appearance = &tile.appearance;
    match (&appearance.icon, appearance.mode) {
        (Some(TileIcon::Image(name)), IconMode::Fill) => Some((
            name,
            PictureFit::Cover {
                focus: appearance.focus,
                zoom: appearance.zoom,
            },
        )),
        _ => None,
    }
}

/// The picture in `tile`'s icon box and its mask, when it has one there.
pub(super) fn icon_picture(tile: &StartTile) -> Option<(&str, IconShape)> {
    match (&tile.appearance.icon, tile.appearance.mode) {
        (Some(TileIcon::Image(name)), IconMode::Icon) => Some((name, tile.appearance.shape)),
        _ => None,
    }
}

/// How a picture in an icon box fits under `shape`: as it is, contained; under
/// a mask, covering it.
pub(super) fn icon_fit(shape: IconShape) -> PictureFit {
    match shape {
        IconShape::AsIs => PictureFit::Contain,
        _ => PictureFit::Cover {
            focus: (50, 50),
            zoom: 100,
        },
    }
}

/// The request for `name` decoded for a box `size` DIPs at `scale`.
pub(super) fn picture_request(
    name: &str,
    fit: PictureFit,
    size: (f32, f32),
    scale: DpiScale,
) -> IconRequest {
    let width = scale.logical_to_physical(size.0).max(1) as u32;
    let height = scale.logical_to_physical(size.1).max(1) as u32;
    let of = IconOf::Picture {
        name: name.to_owned(),
        width,
        height,
        fit,
    };
    IconRequest {
        key: icon_key(&of, width),
        of,
        pixels: width,
    }
}

/// Every picture `tile` draws at `scale`.
pub(super) fn tile_pictures(tile: &StartTile, scale: DpiScale) -> Vec<IconRequest> {
    if let Some((name, fit)) = filled_picture(tile) {
        return vec![picture_request(name, fit, fill_box(tile.size), scale)];
    }
    if let Some((name, shape)) = icon_picture(tile) {
        return icon_sides(tile.size)
            .iter()
            .map(|side| picture_request(name, icon_fit(shape), (*side, *side), scale))
            .collect();
    }
    Vec::new()
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::{PictureFit, picture_request, tile_pictures};
    use crate::config::{IconMode, StartTile, TileAppearance, TileIcon, TileSize, TileTarget};
    use crate::render::DpiScale;

    fn tile(size: TileSize, mode: IconMode) -> StartTile {
        StartTile {
            size,
            label: "Code".to_owned(),
            target: Some(TileTarget::App("Code".to_owned())),
            locked: false,
            record: Some("tile.a".to_owned()),
            label_from_app: false,
            default_name: None,
            target_path: None,
            appearance: TileAppearance {
                icon: Some(TileIcon::Image("9f3c0a17e2b4d861.png".to_owned())),
                mode,
                ..TileAppearance::default()
            },
        }
    }

    #[test]
    fn a_picture_is_asked_for_at_every_box_it_fills_and_each_crop_keys_apart() {
        let scale = DpiScale::from_dots_per_inch(144);
        let filled = tile_pictures(&tile(TileSize::Wide, IconMode::Fill), scale);
        assert_eq!(filled.len(), 1);
        let icons = tile_pictures(&tile(TileSize::Large, IconMode::Icon), scale);
        assert_eq!(icons.len(), 2);
        let cover = |zoom| PictureFit::Cover {
            focus: (50, 50),
            zoom,
        };
        let name = "9f3c0a17e2b4d861.png";
        let at = |fit| picture_request(name, fit, (88.0, 88.0), scale).key;
        assert_ne!(at(cover(100)), at(cover(140)));
        assert_ne!(at(cover(100)), at(PictureFit::Contain));
        assert_eq!(
            picture_request(name, cover(100), (88.0, 88.0), scale).pixels,
            132
        );
    }
}
