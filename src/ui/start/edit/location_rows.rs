//! "Open file location" in Start's menus: the row for an app, a tile or a
//! side panel item, which selects the program in its folder in Explorer. A
//! tile's program is its path, a launcher's target, or for an app tile the
//! listed app's shortcut target, the rematched app's, then the program it was
//! pinned from: the live listing wins over the pin-time snapshot. A quick
//! command's, as a tile or a side panel item, is what it opens: a path, or a
//! listed app's shortcut target. Everything is read from what Start holds, never the disk.
//! No row where no file is known, where Start has probed the path as missing,
//! or in edit mode, which offers nothing that opens.

// -- Crate Imports --
use super::super::commands::SideTarget;
use super::super::{Start, StartRun};
use super::menu_row::{MenuAction, MenuRow};
use crate::config::{StartTile, TileTarget, launcher_named, location_of};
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

    /// The row for a side panel item: a quick command that opens a file, a
    /// folder or an app with a program.
    pub(in crate::ui::start) fn side_location_row(&self, target: &SideTarget) -> Option<MenuRow> {
        let SideTarget::Command(target) = target else {
            return None;
        };
        let command = self.runs.commands.find(target).filter(|_| !self.arrange.editing)?;
        self.location_row(self.command_location(target).as_deref(), &command.name)
    }

    /// What the quick command `target` opens: its path, or its listed app's
    /// shortcut target.
    fn command_location(&self, target: &TileTarget) -> Option<String> {
        let command = self.runs.commands.find(target)?;
        let app = command.app.as_deref().and_then(|app| self.listed_link_target(app));
        self.first_location([command.path.as_deref(), app])
    }

    /// The first program `tile` may offer.
    fn tile_location(&self, tile: &StartTile) -> Option<String> {
        let candidates = match tile.target.as_ref()? {
            target @ TileTarget::Command(_) => return self.command_location(target),
            TileTarget::Path(path) => [Some(path.as_str()), None, None],
            TileTarget::App(name) => [
                self.listed_link_target(name),
                self.apps
                    .identity_of(tile)
                    .and_then(|identity| identity.app.as_deref())
                    .and_then(|rematched| self.listed_link_target(rematched)),
                tile.target_path.as_deref(),
            ],
            TileTarget::Launcher(section) => [
                launcher_named(&self.runs.commands.launchers, section).map(|launcher| launcher.target.as_str()),
                None,
                None,
            ],
            _ => return None,
        };
        self.first_location(candidates)
    }

    /// The first of `candidates` that `location_of` passes. A path Start has
    /// probed as missing is passed over.
    fn first_location<'a>(&self, candidates: impl IntoIterator<Item = Option<&'a str>>) -> Option<String> {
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
