//! The icons Start shows: what a tile's icon is of, and the icons the view
//! on screen wants, so the application can ask for the ones the device lacks.
//! A tile draws its icon when the device holds it and its initial until then.
//! What an icon is of, and the key it is kept under, are `icon_identity`'s.

// -- Crate Imports --
use super::Start;
use super::all_apps::visible_app_rows;
use super::apps::AppList;
use super::draw::requested_slots;
use super::tiles::{merging_icon_side, placements};
use crate::config::{StartItem, StartPage, StartTile, TileSize, TileTarget};
use crate::render::DpiScale;

pub use super::icon_identity::{FileVersion, HeldRevision, IconOf, IconRequest, icon_key};

/// What a tile's icon is of, if it has one: an app, or a path; for a tile
/// whose app `apps` no longer holds, what it shows in its place.
pub(super) fn tile_icon(tile: &StartTile, apps: &AppList) -> Option<IconOf> {
    if let Some(identity) = apps.identity_of(tile) {
        return Some(identity.icon.clone());
    }
    match &tile.target {
        Some(TileTarget::App(name)) => Some(IconOf::App(name.clone())),
        Some(TileTarget::Path(path)) => Some(IconOf::Path(path.clone())),
        _ => None,
    }
}

/// The icon sizes a page item draws, in DIPs. A tile filled by its own
/// picture draws no icon.
fn item_icon_sizes(item: &StartItem, apps: &AppList) -> Vec<(IconOf, f32)> {
    match item {
        StartItem::Tile(tile) => {
            if super::tile_face::filled_picture(tile).is_some() {
                return Vec::new();
            }
            let Some(of) = tile_icon(tile, apps) else {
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
                .filter_map(|tile| tile_icon(tile, apps))
                .map(|of| (of, side))
                .collect()
        }
        StartItem::Label(_) | StartItem::Panel(_) => Vec::new(),
    }
}

/// The icons a page's shown tiles want at `scale`, those of every tab of
/// its panels included, so a tab shows its icons the moment it is picked.
pub fn page_icon_requests(page: &StartPage, scale: DpiScale, apps: &AppList) -> Vec<IconRequest> {
    let mut wanted = Vec::new();
    let shown_rows = crate::config::GRID_ROWS;
    for (item, placed) in page.items.iter().zip(placements(page)) {
        if placed.row >= shown_rows {
            continue;
        }
        let in_tabs = item.tabs().iter().flat_map(|tab| tab.items.iter());
        for item in std::iter::once(item).chain(in_tabs) {
            item_requests(&mut wanted, item, scale, apps);
        }
    }
    wanted
}

/// The icons and pictures one item draws at `scale`.
fn item_requests(wanted: &mut Vec<IconRequest>, item: &StartItem, scale: DpiScale, apps: &AppList) {
    for (of, side) in item_icon_sizes(item, apps) {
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
    /// an open menu's jump list well's, the page's tiles, an open folder's,
    /// the rows All apps or the results show.
    pub fn wanted_icons(&self, scale: DpiScale) -> Vec<IconRequest> {
        let mut wanted = self.picker_pictures(scale);
        let avatar = (self.style, self.account_head().avatar_side);
        wanted.extend(crate::ui::widgets::avatar_request(&self.account.view.picture, avatar, scale));
        if let Some(menu) = &self.arrange.menu {
            let cascade = menu.cascade.as_ref().map_or(&[][..], |cascade| cascade.rows.as_slice());
            super::draw::wanted_well_icons(&[&menu.rows, cascade], scale, &mut wanted);
        }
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
            wanted.extend(page_icon_requests(page, scale, &self.apps));
        }
        if let Some(StartItem::Folder { tiles, .. }) = self.open_folder_item() {
            for of in tiles.iter().filter_map(|tile| tile_icon(tile, &self.apps)) {
                push_request(&mut wanted, of, 32.0, scale);
            }
        }
        if let (Some(StartItem::Tile(tile)), Some(drag)) = (self.lifted_item(), &self.arrange.drag)
        {
            let shown = StartItem::Tile(StartTile {
                size: drag.size,
                ..tile.clone()
            });
            for (of, side) in item_icon_sizes(&shown, &self.apps) {
                push_request(&mut wanted, of, side, scale);
            }
            if let StartItem::Tile(tile) = &shown {
                if let Some(of) = tile_icon(tile, &self.apps) {
                    push_request(&mut wanted, of, merging_icon_side(drag.footprint), scale);
                }
            }
            // The group a merge would make shows both icons at its slots' size.
            let target = drag.merge.and_then(|spot| self.spot_item(spot));
            if let Some(StartItem::Tile(target)) = target {
                let side = requested_slots(target.size.cells()).first().map_or(20.0, |slot| slot.side);
                for of in [tile_icon(target, &self.apps), tile_icon(&tile, &self.apps)].into_iter().flatten() {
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
    use crate::jump::JumpIcon;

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

    #[test]
    fn a_window_s_icon_is_kept_per_revision() {
        let at = |revision| icon_key(&IconOf::Window { bits: 40, process_id: 7, revision, earlier: Box::default() }, 16);
        assert_eq!(at(3), at(3), "one revision, one key");
        assert_ne!(at(3), at(4), "a redraw reads the icon again");
        assert_ne!(at(0), at(u32::MAX), "the ends are apart");
    }

    #[test]
    fn a_jump_list_icon_is_kept_per_location_and_index_or_per_item() {
        let at = |path: &str, index| icon_key(&IconOf::Jump(JumpIcon::Location { path: path.to_owned(), index }), 16);
        let item = |bytes: &[u8]| icon_key(&IconOf::Jump(JumpIcon::Item(bytes.to_vec())), 16);
        assert_eq!(at(r"C:\App\app.exe", 2), at(r"c:\app\APP.exe", 2), "one location, whatever its case");
        assert_ne!(at(r"C:\App\app.exe", 2), at(r"C:\App\app.exe", 3), "another icon in the same file");
        assert_ne!(at(r"C:\App\app.exe", -2), at(r"C:\App\app.exe", 2), "a resource ID is not an index");
        assert_eq!(item(&[4, 0, 9, 9, 0, 0]), item(&[4, 0, 9, 9, 0, 0]));
        assert_ne!(item(&[4, 0, 9, 9, 0, 0]), item(&[4, 0, 9, 8, 0, 0]), "another item");
        assert_ne!(at("", 0), item(&[]), "a location and an item never share a key");
        assert_ne!(item(&[0, 0]), icon_key(&IconOf::Jump(JumpIcon::Item(vec![0, 0])), 32), "and the size counts");
    }

    #[test]
    fn a_location_crafted_to_spell_a_path_never_shares_its_key() {
        let crafted = JumpIcon::Location { path: "x".to_owned(), index: i32::from_le_bytes(*b"pc:\\") };
        assert_ne!(icon_key(&IconOf::Jump(crafted), 16), icon_key(&IconOf::Path(r"c:\lx".to_owned()), 16));
        let item = |bytes: &[u8]| icon_key(&IconOf::Jump(JumpIcon::Item(bytes.to_vec())), 16);
        assert_ne!(item(b"\x02\x00\x00\x00pp"), icon_key(&IconOf::Path("p".to_owned()), 16), "nor an item one");
        let location = |path: &str| icon_key(&IconOf::Jump(JumpIcon::Location { path: path.to_owned(), index: 0 }), 16);
        assert_eq!(location(r"C:\App\app.exe"), location(r"C:\App\app.exe"), "one location is one icon, whichever app names it");
    }
}
