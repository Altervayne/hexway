//! The Apps section's entries before ranking: every runnable tile Start holds,
//! once, then every installed app no tile opens or shows as, each with the
//! face the person gave its app.

// -- Crate Imports --
use super::app_faces::shown_face;
use super::apps::{AppList, StartApp};
use super::catalog::{Entry, EntryRun};
use super::icons::{IconOf, tile_icon};
use super::start_copy::{HINT_OPEN, KIND_ACTION, KIND_APP, KIND_LAUNCHER};
use super::tiles::tile_glyph;
use crate::config::{StartLayout, StartTile, TileTarget};
use crate::locale::Catalog;

/// Control Panel's own entry in the installed apps, which its action stands
/// for, so results name it once.
const CONTROL_PANEL_APP: &str = "Microsoft.Windows.ControlPanel";

/// Every runnable tile, once, then every installed app no tile opens. A
/// pinned app comes first within its rank. Control Panel's app is left out
/// when its action is offered.
pub(super) fn app_entries(
    layout: &StartLayout,
    apps: &AppList,
    catalog: &Catalog,
    control_panel_action: bool,
) -> Vec<Entry> {
    let text = |key| catalog.text(key).to_owned();
    let mut entries: Vec<Entry> = Vec::new();
    let mut add = |tile: &StartTile| {
        let Some(target) = &tile.target else {
            return;
        };
        let subtitle = match target {
            TileTarget::App(_) => text(KIND_APP),
            TileTarget::Path(path) => path.clone(),
            TileTarget::Url(url) => url.clone(),
            TileTarget::Launcher(_) => text(KIND_LAUNCHER),
            TileTarget::Builtin(_) => text(KIND_ACTION),
            TileTarget::Command(_) | TileTarget::Routine(_) => return,
        };
        let duplicate = entries.iter().any(|entry| {
            entry.title == tile.label
                && entry.run == EntryRun::Open(target.clone(), tile.label.clone())
        });
        if !duplicate {
            entries.push(Entry {
                title: tile.label.clone(),
                subtitle,
                hint: HINT_OPEN,
                glyph: tile_glyph(tile),
                matched: (0, 0),
                run: EntryRun::Open(target.clone(), tile.label.clone()),
                record: tile.record.clone(),
                icon: tile_icon(tile, apps),
                app: listed_app(tile, apps).cloned().map(Box::new),
                keywords: String::new(),
                off: false,
            });
        }
    };
    layout.tiles().for_each(&mut add);
    for app in &apps.apps {
        let target = app.target();
        // A tile showing as this app, its own app gone, counts as pinning it.
        let pinned = entries.iter().any(|entry| {
            matches!(&entry.run, EntryRun::Open(opened, _) if *opened == target)
                || entry.app.as_ref().is_some_and(|held| held.parsing_name.eq_ignore_ascii_case(&app.parsing_name))
        });
        if !pinned {
            entries.push(Entry {
                title: app.name.clone(),
                subtitle: text(KIND_APP),
                hint: HINT_OPEN,
                glyph: tile_glyph(&StartTile {
                    size: crate::config::TileSize::Medium,
                    label: app.name.clone(),
                    target: Some(target.clone()),
                    locked: false,
                    record: None,
                    label_from_app: false,
                    default_name: None,
                    target_path: None,
                    appearance: Default::default(),
                }),
                matched: (0, 0),
                run: EntryRun::Open(target.clone(), app.name.clone()),
                record: None,
                icon: Some(IconOf::App(app.parsing_name.clone())),
                app: Some(Box::new(app.clone())),
                keywords: String::new(),
                off: false,
            });
        }
    }
    if control_panel_action {
        entries.retain(|entry| {
            !entry.app.as_ref().is_some_and(|app| app.parsing_name.eq_ignore_ascii_case(CONTROL_PANEL_APP))
        });
    }
    for entry in &mut entries {
        let (icon, glyph) = shown_face(&layout.app_icons, entry.icon.take(), entry.glyph);
        entry.icon = icon;
        entry.glyph = glyph;
    }
    entries
}

/// The installed app a tile opens: its own, else, its own gone, the one now
/// listed for its program, which it shows as.
fn listed_app<'apps>(tile: &StartTile, apps: &'apps AppList) -> Option<&'apps StartApp> {
    let Some(TileTarget::App(name)) = &tile.target else {
        return None;
    };
    let named = |name: &str| apps.apps.iter().find(|app| app.parsing_name.eq_ignore_ascii_case(name));
    named(name).or_else(|| named(apps.identity_of(tile)?.app.as_deref()?))
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::app_entries;
    use crate::config::{StartItem, StartLayout, StartPage, StartTile, TileSize, TileTarget};
    use crate::locale::Catalog;
    use crate::ui::start::IconOf;
    use crate::ui::start::apps::{AppList, StartApp, TileIdentity};

    #[test]
    fn a_tile_showing_as_the_app_now_listed_is_its_one_row_with_its_well() {
        const OLD: &str = r"{6D809377}\ArtCraft\ArtCraft.exe";
        const PROGRAM: &str = r"C:\Tools\ArtCraft\artcraft.exe";
        let tile = StartTile {
            size: TileSize::Medium,
            label: "ArtCraft".to_owned(),
            target: Some(TileTarget::App(OLD.to_owned())),
            locked: false,
            record: Some("tile.t".to_owned()),
            label_from_app: true,
            default_name: None,
            target_path: Some(PROGRAM.to_owned()),
            appearance: Default::default(),
        };
        let layout = StartLayout {
            pages: vec![StartPage::flowing(None, vec![StartItem::Tile(tile)], None)],
            ..StartLayout::default()
        };
        let listed = StartApp {
            name: "ArtCraft".to_owned(),
            parsing_name: "ArtCraft.Desktop.2".to_owned(),
            link_target: Some(PROGRAM.to_owned()),
            module: None,
            is_new: false,
            jump_id: "ArtCraft.Desktop.2".to_owned(),
        };
        let apps = AppList {
            apps: vec![listed.clone()],
            known: true,
            identities: vec![TileIdentity {
                parsing_name: OLD.to_owned(),
                target_path: Some(PROGRAM.to_owned()),
                name: Some("ArtCraft".to_owned()),
                icon: IconOf::App(listed.parsing_name.clone()),
                app: Some(listed.parsing_name.clone()),
                update_to: Some(listed.parsing_name.clone()),
            }],
        };
        let entries = app_entries(&layout, &apps, Catalog::english(), false);
        assert_eq!(entries.len(), 1, "one row for the app");
        assert_eq!(entries[0].record.as_deref(), Some("tile.t"), "the tile's");
        assert_eq!(entries[0].app.as_deref(), Some(&listed), "with the app's jump list well");
    }
}
