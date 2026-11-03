//! "Open file location" in Start's menus: the row for an app or a tile, which
//! selects the program in its folder in Explorer. A tile's program is its
//! path, or for an app tile the listed app's shortcut target, the rematched
//! app's, then the program it was pinned from: the live listing wins over the
//! pin-time snapshot. No row where no file is known, where Start has probed
//! the path as missing, or in edit mode, which offers nothing that opens.

// -- Crate Imports --
use super::super::{Start, StartRun};
use super::menu_row::{MenuAction, MenuRow};
use crate::config::{StartTile, TileTarget, location_of};
use crate::ui::copy::OPEN_FILE_LOCATION;
use crate::ui::glyphs::glyph_edit;

impl Start {
    /// The row that opens `path`'s folder, or `None` when `path` names no place
    /// Explorer can show.
    pub(in crate::ui::start) fn location_row(&self, path: Option<&str>, label: &str) -> Option<MenuRow> {
        let path = location_of(path?)?;
        Some(MenuRow::new(
            self.text(OPEN_FILE_LOCATION),
            Some(&glyph_edit::FOLDER),
            MenuAction::Run(StartRun::OpenLocation {
                path,
                label: label.to_owned(),
            }),
        ))
    }

    /// The row for `tile`, on the page, in a tab or in an open group.
    pub(in crate::ui::start) fn tile_location_row(&self, tile: &StartTile) -> Option<MenuRow> {
        if self.arrange.editing {
            return None;
        }
        self.location_row(self.tile_location(tile).as_deref(), &tile.label)
    }

    /// The first program `tile` may offer, as `location_of` passes it. A path
    /// Start has probed as missing is passed over.
    fn tile_location(&self, tile: &StartTile) -> Option<String> {
        let candidates = match tile.target.as_ref()? {
            TileTarget::Path(path) => [Some(path.as_str()), None, None],
            TileTarget::App(name) => [
                self.listed_link_target(name),
                self.apps
                    .identity_of(tile)
                    .and_then(|identity| identity.app.as_deref())
                    .and_then(|rematched| self.listed_link_target(rematched)),
                tile.target_path.as_deref(),
            ],
            _ => return None,
        };
        candidates
            .into_iter()
            .flatten()
            .filter(|path| !self.statuses.iter().any(|(probed, _)| probed.eq_ignore_ascii_case(path)))
            .find_map(location_of)
    }

    /// The program the shortcut of the listed app `parsing_name` points at.
    fn listed_link_target(&self, parsing_name: &str) -> Option<&str> {
        self.apps
            .apps
            .iter()
            .find(|app| app.parsing_name.eq_ignore_ascii_case(parsing_name))
            .and_then(|app| app.link_target.as_deref())
    }
}
