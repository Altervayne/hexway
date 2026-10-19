//! The Apps section's entries before ranking: every runnable tile Start holds,
//! once, then every installed app no tile opens, each with the face the
//! person gave its app.

// -- Crate Imports --
use super::app_faces::shown_face;
use super::apps::AppList;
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
                icon: tile_icon(tile),
                app: match target {
                    TileTarget::App(name) => apps
                        .apps
                        .iter()
                        .find(|app| app.parsing_name.eq_ignore_ascii_case(name))
                        .cloned()
                        .map(Box::new),
                    _ => None,
                },
                keywords: String::new(),
                off: false,
            });
        }
    };
    layout.tiles().for_each(&mut add);
    for app in &apps.apps {
        let target = app.target();
        let pinned = entries
            .iter()
            .any(|entry| matches!(&entry.run, EntryRun::Open(opened, _) if *opened == target));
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
