//! The installed apps as Start lists them: All apps' rows, the apps results
//! find, and what pinning writes. The application hands the list over after
//! each enumeration; until the first one lands it is unknown, and All apps
//! says it is loading.

// -- Crate Imports --
use crate::config::{StartItem, StartLayout, StartTile, TileTarget};
use crate::locale::folded_text;

/// One installed app.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct StartApp {
    pub name: String,
    /// What a tile pinned from it opens: `shell:AppsFolder\<parsing name>`.
    pub parsing_name: String,
    /// The program a shortcut points at, for "Open file location".
    pub link_target: Option<String>,
    /// It appeared since Start first listed the apps, and has not been opened.
    pub is_new: bool,
}

/// The installed apps, by name, and whether a first enumeration landed.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct AppList {
    pub apps: Vec<StartApp>,
    pub known: bool,
}

impl StartApp {
    /// The target a tile pinned from this app opens.
    pub fn target(&self) -> TileTarget {
        TileTarget::App(self.parsing_name.clone())
    }
}

/// Where the tile for `app` is pinned, if anywhere: its page, its index on the
/// page, and its index in a folder.
pub(super) fn pinned_place(
    layout: &StartLayout,
    parsing_name: &str,
) -> Option<(usize, usize, Option<usize>)> {
    let opens = |tile: &StartTile| matches!(&tile.target, Some(TileTarget::App(name)) if name.eq_ignore_ascii_case(parsing_name));
    for (page_index, page) in layout.pages.iter().enumerate() {
        for (index, item) in page.items.iter().enumerate() {
            match item {
                StartItem::Tile(tile) if opens(tile) => {
                    return Some((page_index, index, None));
                }
                StartItem::Folder { tiles, .. } => {
                    if let Some(inner) = tiles.iter().position(opens) {
                        return Some((page_index, index, Some(inner)));
                    }
                }
                StartItem::Tile(_) => {}
            }
        }
    }
    None
}

/// Give each app tile with no label of its own the installed app's name;
/// whether any label changed.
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
            .find(|app| app.parsing_name.eq_ignore_ascii_case(parsing_name));
        if let Some(app) = found.filter(|app| app.name != tile.label) {
            tile.label = app.name.clone();
            changed = true;
        }
    };
    for item in layout
        .pages
        .iter_mut()
        .flat_map(|page| page.items.iter_mut())
    {
        match item {
            StartItem::Tile(tile) => name(tile),
            StartItem::Folder { tiles, .. } => tiles.iter_mut().for_each(&mut name),
        }
    }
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
                is_new: false,
            }],
            known: true,
        };
        assert!(name_app_tiles(&mut layout, &apps));
        let labels: Vec<&str> = layout.pages[0]
            .items
            .iter()
            .map(|item| match item {
                StartItem::Tile(tile) => tile.label.as_str(),
                StartItem::Folder { name, .. } => name.as_str(),
            })
            .collect();
        assert_eq!(labels, ["Calculator", "Sums", "Paint"]);
        assert!(!name_app_tiles(&mut layout, &apps));
    }
}
