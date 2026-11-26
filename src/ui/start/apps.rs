//! The installed apps as Start lists them: All apps' rows, the apps results
//! find, and what pinning writes. The application hands the list over after
//! each enumeration; until the first one lands it is unknown, and All apps
//! says it is loading. With it come the tiles whose app the list no longer
//! holds under their stored name, and what each shows in its place, which
//! the application works out and nothing writes.

// -- Crate Imports --
use super::icons::IconOf;
use crate::config::{ItemAddress, StartLayout, StartTile, TileTarget};
use crate::locale::folded_text;
use crate::ui::ModuleLogo;

/// One installed app.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct StartApp {
    pub name: String,
    /// What a tile pinned from it opens: `shell:AppsFolder\<parsing name>`.
    pub parsing_name: String,
    /// The program a shortcut points at, for "Open file location".
    pub link_target: Option<String>,
    /// The module whose program this is, in Hexway's own folder: Start draws
    /// its logo in place of the shell's icon.
    pub module: Option<ModuleLogo>,
    /// It appeared since Start first listed the apps, and has not been opened.
    pub is_new: bool,
    /// The ID Windows keeps its jump list under.
    pub jump_id: String,
}

/// The installed apps, by name, whether a first enumeration landed, and what
/// the tiles whose app is gone show instead.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct AppList {
    pub apps: Vec<StartApp>,
    pub known: bool,
    pub identities: Vec<TileIdentity>,
}

/// What an app tile shows when the list no longer holds its app: the app now
/// listed for its program, or the program itself.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TileIdentity {
    /// The tile's stored app, by parsing name, and the program it falls
    /// back to.
    pub parsing_name: String,
    pub target_path: Option<String>,
    /// The name it shows with no label of its own; `None` keeps the one its
    /// stored target gives.
    pub name: Option<String>,
    pub icon: IconOf,
    /// The app now listed for its program, by parsing name, which it shows
    /// as; `name` is that app's.
    pub app: Option<String>,
    /// That app again, when "Update tile" may point the tile at it: Start
    /// holds no tile of it yet.
    pub update_to: Option<String>,
}

impl StartApp {
    /// The target a tile pinned from this app opens.
    pub fn target(&self) -> TileTarget {
        TileTarget::App(self.parsing_name.clone())
    }
}

impl AppList {
    /// What `tile` shows in place of its app, when the list no longer holds
    /// that app.
    pub(super) fn identity_of(&self, tile: &StartTile) -> Option<&TileIdentity> {
        let Some(TileTarget::App(name)) = &tile.target else {
            return None;
        };
        self.identities.iter().find(|identity| {
            identity.parsing_name.eq_ignore_ascii_case(name) && identity.target_path == tile.target_path
        })
    }
}

/// Where the tile for `app` is pinned, if anywhere, as an edit names it.
pub(super) fn pinned_place(layout: &StartLayout, parsing_name: &str) -> Option<ItemAddress> {
    layout.tile_address(|tile| matches!(&tile.target, Some(TileTarget::App(name)) if name.eq_ignore_ascii_case(parsing_name)))
}

/// Give each app tile with no label of its own the installed app's name, or
/// the name it shows in place of an app the list no longer holds; whether
/// any label changed.
pub(super) fn name_app_tiles(layout: &mut StartLayout, apps: &AppList) -> bool {
    let mut changed = false;
    let mut name = |tile: &mut StartTile| {
        let Some(TileTarget::App(parsing_name)) = &tile.target else {
            return;
        };
        if !tile.label_from_app {
            return;
        }
        let found = apps
            .apps
            .iter()
            .find(|app| app.parsing_name.eq_ignore_ascii_case(parsing_name))
            .map(|app| &app.name)
            .or_else(|| apps.identity_of(tile)?.name.as_ref());
        if let Some(name) = found.filter(|name| **name != tile.label) {
            tile.label = name.clone();
            changed = true;
        }
    };
    layout.tiles_mut().for_each(&mut name);
    changed
}

/// The letter an app files under in All apps: its first letter folded as the
/// search folds it (an accented capital files under its plain letter), upper
/// case, or `#` for a name that starts with anything else.
pub(super) fn section_letter(name: &str) -> char {
    folded_text(name.trim_start())
        .chars()
        .next()
        .filter(char::is_ascii_alphabetic)
        .map_or('#', |letter| letter.to_ascii_uppercase())
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::{AppList, StartApp, name_app_tiles, section_letter};
    use crate::config::{StartItem, StartLayout, StartPage, StartTile, TileSize, TileTarget};

    #[test]
    fn an_app_files_under_its_first_letter_or_the_hash() {
        assert_eq!(section_letter("calculator"), 'C');
        assert_eq!(section_letter("  Paint"), 'P');
        assert_eq!(section_letter("7-Zip"), '#');
        assert_eq!(section_letter("\u{C9}diteur"), 'E');
        assert_eq!(section_letter("\u{152}uvre"), 'O');
    }

    fn app_tile(label: &str, parsing_name: &str, label_from_app: bool) -> StartItem {
        StartItem::Tile(StartTile {
            size: TileSize::Medium,
            label: label.to_owned(),
            target: Some(TileTarget::App(parsing_name.to_owned())),
            locked: false,
            record: None,
            label_from_app,
            default_name: None,
            target_path: None,
            appearance: Default::default(),
        })
    }

    #[test]
    fn an_app_tile_without_its_own_label_shows_the_app_name() {
        let calculator = "Microsoft.WindowsCalculator_8wekyb3d8bbwe!App";
        let mut layout = StartLayout {
            pages: vec![StartPage::flowing(
                None,
                vec![
                    app_tile("WindowsCalculator", calculator, true),
                    app_tile("Sums", calculator, false),
                    app_tile("Paint", "Microsoft.Paint_8wekyb3d8bbwe!App", true),
                ],
                None,
            )],
            ..StartLayout::default()
        };
        let apps = AppList {
            apps: vec![StartApp {
                name: "Calculator".to_owned(),
                parsing_name: calculator.to_lowercase(),
                link_target: None,
                module: None,
                is_new: false,
                jump_id: calculator.to_lowercase(),
            }],
            known: true,
            identities: Vec::new(),
        };
        assert!(name_app_tiles(&mut layout, &apps));
        let labels: Vec<&str> = layout.pages[0]
            .items
            .iter()
            .map(|item| match item {
                StartItem::Tile(tile) => tile.label.as_str(),
                StartItem::Folder { name, .. } => name.as_str(),
                StartItem::Label(label) => label.text.as_str(),
                StartItem::Panel(panel) => panel.record.as_str(),
            })
            .collect();
        assert_eq!(labels, ["Calculator", "Sums", "Paint"]);
        assert!(!name_app_tiles(&mut layout, &apps));
    }

    #[test]
    fn a_stale_path_form_tile_shows_the_app_now_listed_for_its_program() {
        use super::TileIdentity;
        use crate::ui::start::icons::{IconOf, tile_icon};
        const OLD: &str = r"{6D809377-6AF0-444B-8957-A3773F02200E}\ArtCraft\ArtCraft.exe";
        const PROGRAM: &str = r"C:\Tools\ArtCraft\artcraft.exe";
        let tile = |label_from_app: bool| {
            let StartItem::Tile(tile) = app_tile("ArtCraft.exe", OLD, label_from_app) else {
                unreachable!("a tile");
            };
            StartItem::Tile(StartTile { target_path: Some(PROGRAM.to_owned()), ..tile })
        };
        let mut layout = StartLayout {
            pages: vec![StartPage::flowing(None, vec![tile(true), tile(false)], None)],
            ..StartLayout::default()
        };
        let apps = AppList {
            apps: Vec::new(),
            known: true,
            identities: vec![TileIdentity {
                parsing_name: OLD.to_lowercase(),
                target_path: Some(PROGRAM.to_owned()),
                name: Some("ArtCraft".to_owned()),
                icon: IconOf::App("ArtCraft.Desktop.2".to_owned()),
                app: Some("ArtCraft.Desktop.2".to_owned()),
                update_to: Some("ArtCraft.Desktop.2".to_owned()),
            }],
        };
        assert!(name_app_tiles(&mut layout, &apps));
        let tiles: Vec<&StartTile> = layout.tiles().collect();
        assert_eq!(tiles[0].label, "ArtCraft", "its app's name");
        assert_eq!(tiles[1].label, "ArtCraft.exe", "a label of its own stays");
        assert_eq!(tile_icon(tiles[1], &apps), Some(IconOf::App("ArtCraft.Desktop.2".to_owned())), "its app's icon");
        let elsewhere = StartTile { target_path: Some(r"D:\Other\artcraft.exe".to_owned()), ..tiles[0].clone() };
        assert_eq!(tile_icon(&elsewhere, &apps), Some(IconOf::App(OLD.to_owned())), "another program: as stored");
    }
}
