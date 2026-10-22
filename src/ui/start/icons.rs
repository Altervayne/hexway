//! The icons Start shows: what each is of (an installed app, or a file,
//! folder or program a tile opens), the key it is kept under on the device,
//! derived from what it is of and its exact pixel size, and the icons the view
//! on screen wants, so the application can ask for the ones the device lacks.
//! A tile draws its icon when the device holds it and its initial until then.

// -- Crate Imports --
use super::Start;
use super::all_apps::visible_app_rows;
use super::draw::requested_slots;
use super::tile_face::PictureFit;
use super::tiles::{merging_icon_side, placements};
use crate::config::{StartItem, StartPage, StartTile, TileSize, TileTarget};
use crate::render::DpiScale;

/// What an icon is of.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub enum IconOf {
    /// An installed app, by its AppsFolder parsing name.
    App(String),
    /// A file, folder or program.
    Path(String),
    /// Another app's window's own icon, by the window's handle bits and the
    /// process it belongs to.
    Window { bits: isize, process_id: u32 },
    /// A tile's own picture, decoded for a box of `width` by `height` pixels.
    Picture {
        name: String,
        width: u32,
        height: u32,
        fit: PictureFit,
    },
    /// The picture the person chose for an app, decoded square for whatever
    /// box it is drawn in.
    AppPicture { name: String, fit: PictureFit },
    /// The Windows account picture, covering a box of `width` by `height`
    /// pixels; `generation` changes with the picture.
    AccountPicture { width: u32, height: u32, generation: u32 },
}

/// An icon the view wants, at its exact pixel size, under its key.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct IconRequest {
    pub key: u64,
    pub of: IconOf,
    pub pixels: u32,
}

/// The key an icon of `of` at `pixels` is kept under: FNV-1a over what it is
/// of and its size, the same in every run.
pub fn icon_key(of: &IconOf, pixels: u32) -> u64 {
    let mut hash: u64 = 0xcbf2_9ce4_8422_2325;
    let mut mix = |byte: u8| {
        hash ^= u64::from(byte);
        hash = hash.wrapping_mul(0x0000_0100_0000_01b3);
    };
    let window_text;
    let crop_of = |fit: &PictureFit| match fit {
        PictureFit::Contain => [0; 6],
        PictureFit::Cover { focus, zoom } => {
            let [across_low, across_high] = focus.0.to_le_bytes();
            let [down_low, down_high] = focus.1.to_le_bytes();
            let [zoom_low, zoom_high] = zoom.to_le_bytes();
            [across_low, across_high, down_low, down_high, zoom_low, zoom_high]
        }
    };
    let (kind, text) = match of {
        IconOf::App(name) => (b'a', name.as_str()),
        IconOf::Path(path) => (b'p', path.as_str()),
        IconOf::Window { bits, process_id } => {
            window_text = format!("{bits}:{process_id}");
            (b'w', window_text.as_str())
        }
        // The width is the request's pixel count, mixed in below.
        IconOf::Picture {
            name,
            width: _,
            height,
            fit,
        } => {
            height.to_le_bytes().into_iter().for_each(&mut mix);
            crop_of(fit).into_iter().for_each(&mut mix);
            mix(u8::from(matches!(fit, PictureFit::Cover { .. })));
            (b'i', name.as_str())
        }
        IconOf::AppPicture { name, fit } => {
            crop_of(fit).into_iter().for_each(&mut mix);
            mix(u8::from(matches!(fit, PictureFit::Cover { .. })));
            (b'q', name.as_str())
        }
        IconOf::AccountPicture { width: _, height, generation } => {
            height.to_le_bytes().into_iter().for_each(&mut mix);
            generation.to_le_bytes().into_iter().for_each(&mut mix);
            (b'u', "")
        }
    };
    mix(kind);
    text.to_lowercase().bytes().for_each(&mut mix);
    pixels.to_le_bytes().into_iter().for_each(&mut mix);
    hash
}

/// What a tile's icon is of, if it has one: an app, or a path.
pub(super) fn tile_icon(tile: &StartTile) -> Option<IconOf> {
    match &tile.target {
        Some(TileTarget::App(name)) => Some(IconOf::App(name.clone())),
        Some(TileTarget::Path(path)) => Some(IconOf::Path(path.clone())),
        _ => None,
    }
}

/// The icon sizes a page item draws, in DIPs. A tile filled by its own
/// picture draws no icon.
fn item_icon_sizes(item: &StartItem) -> Vec<(IconOf, f32)> {
    match item {
        StartItem::Tile(tile) => {
            if super::tile_face::filled_picture(tile).is_some() {
                return Vec::new();
            }
            let Some(of) = tile_icon(tile) else {
                return Vec::new();
            };
            match tile.size {
                TileSize::Small => vec![(of, 24.0)],
                TileSize::Medium | TileSize::Wide => vec![(of, 32.0)],
                TileSize::Large => vec![(of.clone(), 24.0), (of, 48.0)],
            }
        }
        StartItem::Folder { tiles, size, .. } => {
            let slots = requested_slots(size.cells());
            let side = slots.first().map_or(20.0, |slot| slot.side);
            tiles
                .iter()
                .take(slots.len())
                .filter_map(tile_icon)
                .map(|of| (of, side))
                .collect()
        }
        StartItem::Label(_) | StartItem::Panel(_) => Vec::new(),
    }
}

/// The icons a page's shown tiles want at `scale`, those of every tab of
/// its panels included, so a tab shows its icons the moment it is picked.
pub fn page_icon_requests(page: &StartPage, scale: DpiScale) -> Vec<IconRequest> {
    let mut wanted = Vec::new();
    let shown_rows = crate::config::GRID_ROWS;
    for (item, placed) in page.items.iter().zip(placements(page)) {
        if placed.row >= shown_rows {
            continue;
        }
        let in_tabs = item.tabs().iter().flat_map(|tab| tab.items.iter());
        for item in std::iter::once(item).chain(in_tabs) {
            item_requests(&mut wanted, item, scale);
        }
    }
    wanted
}

/// The icons and pictures one item draws at `scale`.
fn item_requests(wanted: &mut Vec<IconRequest>, item: &StartItem, scale: DpiScale) {
    for (of, side) in item_icon_sizes(item) {
        push_request(wanted, of, side, scale);
    }
    if let StartItem::Tile(tile) = item {
        for request in super::tile_face::tile_pictures(tile, scale) {
            if !wanted.iter().any(|wanted| wanted.key == request.key) {
                wanted.push(request);
            }
        }
    }
}

fn push_request(wanted: &mut Vec<IconRequest>, of: IconOf, side: f32, scale: DpiScale) {
    let pixels = scale.logical_to_physical(side).max(1) as u32;
    let key = icon_key(&of, pixels);
    if !wanted.iter().any(|request| request.key == key) {
        wanted.push(IconRequest { key, of, pixels });
    }
}

impl Start {
    /// The icons the view on screen wants at `scale`: the account's picture,
    /// the page's tiles, an open folder's, the rows All apps or the results
    /// show.
    pub fn wanted_icons(&self, scale: DpiScale) -> Vec<IconRequest> {
        let mut wanted = self.picker_pictures(scale);
        wanted.extend(crate::ui::widgets::avatar_request(&self.account.view.picture, self.style, scale));
        if self.in_results() {
            for line in &self.lines {
                if let super::catalog::ResultLine::Entry(entry) = line {
                    if let Some(of) = &entry.icon {
                        push_request(&mut wanted, of.clone(), 24.0, scale);
                    }
                }
            }
            return wanted;
        }
        if self.arrange.all_apps.is_some() {
            for app in visible_app_rows(self) {
                let of = IconOf::App(app.parsing_name.clone());
                let glyph = super::tiles::TileGlyph::Letter('?');
                let (icon, _) = super::app_faces::shown_face(&self.layout.app_icons, Some(of), glyph);
                if let Some(of) = icon {
                    push_request(&mut wanted, of, 24.0, scale);
                }
            }
            return wanted;
        }
        if let Some(page) = self.layout.pages.get(self.page) {
            wanted.extend(page_icon_requests(page, scale));
        }
        if let Some(StartItem::Folder { tiles, .. }) = self.open_folder_item() {
            for of in tiles.iter().filter_map(tile_icon) {
                push_request(&mut wanted, of, 32.0, scale);
            }
        }
        if let (Some(StartItem::Tile(tile)), Some(drag)) = (self.lifted_item(), &self.arrange.drag)
        {
            let shown = StartItem::Tile(StartTile {
                size: drag.size,
                ..tile.clone()
            });
            for (of, side) in item_icon_sizes(&shown) {
                push_request(&mut wanted, of, side, scale);
            }
            if let StartItem::Tile(tile) = &shown {
                if let Some(of) = tile_icon(tile) {
                    push_request(&mut wanted, of, merging_icon_side(drag.footprint), scale);
                }
            }
            // The group a merge would make shows both icons at its slots' size.
            let target = drag.merge.and_then(|spot| self.spot_item(spot));
            if let Some(StartItem::Tile(target)) = target {
                let side = requested_slots(target.size.cells()).first().map_or(20.0, |slot| slot.side);
                for of in [tile_icon(target), tile_icon(&tile)].into_iter().flatten() {
                    push_request(&mut wanted, of, side, scale);
                }
            }
        }
        wanted
    }

    /// Icons arrived on the device: the layers that draw them paint again.
    pub fn icons_arrived(&mut self) {
        self.motion.page_changed_in_place();
        if self.arrange.folder.is_some() {
            self.motion.overlay_changed(false);
        }
    }
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::{IconOf, icon_key};

    #[test]
    fn a_key_depends_on_what_and_how_big_and_never_on_letter_case() {
        let app = IconOf::App("Microsoft.WindowsTerminal_8wekyb3d8bbwe!App".to_owned());
        assert_eq!(icon_key(&app, 32), icon_key(&app, 32));
        assert_ne!(icon_key(&app, 32), icon_key(&app, 48));
        let same_path = IconOf::Path(r"c:\tools\x.exe".to_owned());
        assert_eq!(
            icon_key(&IconOf::Path(r"C:\Tools\x.exe".to_owned()), 24),
            icon_key(&same_path, 24)
        );
        assert_ne!(
            icon_key(&IconOf::App("x".to_owned()), 24),
            icon_key(&IconOf::Path("x".to_owned()), 24)
        );
    }
}
