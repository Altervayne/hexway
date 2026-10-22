//! A setup file's Start pages. Added, they go after the person's, a layout
//! still showing its first tiles written first as it shows, and an app or
//! path the person's Start already shows, on a page, in a group or in any
//! tab, is not pinned twice. In place of the person's, every record of a
//! layout class (page, folder, tile, label, tab panel, tab) goes but a `config.ini`
//! launcher's locked tile, which moves to the first free cell of the first
//! page the file brings, and the Quickbar and the layout lock become the
//! file's, each Quickbar entry naming what the import mapped it to or left
//! out. The Terminal choice is set when the file has one, in either way, and
//! never taken away when it has none.

// -- Std Imports --
use std::collections::HashSet;

// -- Crate Imports --
use super::import::{ImportMode, ImportPlan, LeftOut};
use super::import_records::{Map, insert, lines_of};
use crate::config::ini::{IniDocument, IniSection};
use crate::config::look::SettingKey;
use crate::config::settings::{SettingsStore, StoreOperation};
use crate::config::start::{
    IdDrawer, TerminalChoice, is_layout_record, materialize_layout, resolve_start_layout,
};

/// Plan the file's pages, then their folders and tiles, into `plan`.
pub(super) fn plan_layout(
    store: &SettingsStore,
    document: &IniDocument,
    mode: ImportMode,
    ids: &mut IdDrawer<'_>,
    map: &mut Map,
    plan: &mut ImportPlan,
) {
    let mut pages: Vec<&IniSection> = document
        .sections()
        .iter()
        .filter(|section| section.name.to_ascii_lowercase().starts_with("page."))
        .collect();
    if pages.is_empty() {
        return;
    }
    let shown = resolve_start_layout(store.start(), &[]);
    let replacing = mode == ImportMode::ReplacePages;
    let pinned: HashSet<String> = if replacing {
        HashSet::new()
    } else {
        shown_targets(&shown)
    };
    // Each locked tile, and the cell keys it holds from the page it leaves.
    let mut locked: Vec<(String, Vec<String>)> = Vec::new();
    if replacing {
        let records = store.record_keys(&is_layout_record);
        for (section, keys) in records {
            let launcher = keys.iter().any(|(key, value)| {
                key == "target"
                    && value
                        .get(..7)
                        .is_some_and(|head| head.eq_ignore_ascii_case("config:"))
            });
            if launcher && section.starts_with("tile.") {
                let cell_keys = keys
                    .iter()
                    .map(|(key, _)| key.to_ascii_lowercase())
                    .filter(|key| key == "col" || key == "row")
                    .collect();
                locked.push((section, cell_keys));
                continue;
            }
            if section.starts_with("page.") {
                plan.removes.pages += 1;
            } else if section.starts_with("tile.") {
                plan.removes.tiles += 1;
                if keys.iter().any(|(key, _)| key.eq_ignore_ascii_case("migrated_from")) {
                    plan.removes.handed_over += 1;
                }
            }
            plan.operations
                .push(StoreOperation::RemoveRecord { section });
        }
        if store.start().shows_seed() {
            plan.removes.pages += shown.pages.len();
            plan.removes.tiles += shown.tiles().count();
        }
    } else if store.start().shows_seed() {
        plan.operations
            .extend(materialize_layout(store.start(), ids));
    }
    let order_of = |section: &IniSection| {
        section
            .entry("order")
            .and_then(|entry| entry.value.trim().parse::<u32>().ok())
            .unwrap_or(u32::MAX)
    };
    pages.sort_by_key(|section| order_of(section));
    let first_order = if replacing {
        0
    } else {
        shown.pages.len() as u32
    };
    let mut first_page = None;
    for (index, page) in pages.into_iter().enumerate() {
        let fresh = format!("page.{}", ids.draw());
        let order = (first_order + index as u32 + 1).to_string();
        let rewrite = |key: &str, value: &str| {
            Some(Some(if key == "order" {
                order.clone()
            } else {
                value.to_owned()
            }))
        };
        if let Some(lines) = lines_of(page, &fresh, map, plan, &rewrite) {
            map.put(&page.name, fresh.clone());
            plan.operations.push(insert(&fresh, lines));
            plan.pages += 1;
            first_page.get_or_insert(fresh);
        }
    }
    super::import_tiles::plan_children(document, ids, map, &pinned, plan);
    if replacing {
        replace_start_keys(store, document, map, plan);
        if let Some(page) = first_page {
            for (index, (tile, cell_keys)) in locked.into_iter().enumerate() {
                let set = |key: &str, value: String| StoreOperation::SetKey {
                    section: tile.clone(),
                    key: key.to_owned(),
                    value,
                };
                plan.operations.push(set("parent", page.clone()));
                plan.operations
                    .push(set("order", (10_000 + index).to_string()));
                // On the file's page it takes the first free cell, not its old one.
                for key in cell_keys {
                    plan.operations.push(StoreOperation::RemoveKey {
                        section: tile.clone(),
                        key,
                    });
                }
            }
        }
    }
}

/// What the person's Start shows, wherever a tile sits, by target in lower
/// case.
fn shown_targets(shown: &crate::config::StartLayout) -> HashSet<String> {
    shown
        .tiles()
        .filter_map(|tile| {
            tile.target
                .as_ref()
                .map(|target| target.to_text().to_ascii_lowercase())
        })
        .collect()
}

/// The file's Terminal choice, set only: a file that has none (one made
/// before the key existed) never erases the person's. A quick command it
/// names comes as the import mapped it, or the choice stays out.
pub(super) fn plan_terminal(store: &SettingsStore, document: &IniDocument, map: &Map, plan: &mut ImportPlan) {
    let key = SettingKey::StartTerminal;
    let Some(written) = document
        .section(key.section())
        .and_then(|section| section.entry(key.name()))
        .map(|entry| entry.value.trim().to_ascii_lowercase())
        .filter(|value| !value.is_empty())
    else {
        return;
    };
    let value = match TerminalChoice::parse(&written) {
        Ok(TerminalChoice::Command(_)) => map.get(&written),
        Ok(_) => Some(written),
        Err(_) => None,
    };
    let Some(value) = value else {
        plan.leave_out(LeftOut::Unresolved, 1);
        return;
    };
    if store.setting_text(key).as_deref() == Some(value.as_str()) {
        return;
    }
    plan.operations.push(StoreOperation::SetKey {
        section: key.section().to_owned(),
        key: key.name().to_owned(),
        value,
    });
    plan.settings += 1;
}

/// The Quickbar and the layout lock made the file's: set as it writes them,
/// removed where it writes none.
fn replace_start_keys(
    store: &SettingsStore,
    document: &IniDocument,
    map: &Map,
    plan: &mut ImportPlan,
) {
    let written = |key: SettingKey| {
        document
            .section(key.section())
            .and_then(|section| section.entry(key.name()))
            .map(|entry| entry.value.trim().to_owned())
    };
    let band = written(SettingKey::StartBand).map(|band| {
        band.split(',')
            .map(str::trim)
            .filter(|entry| !entry.is_empty())
            .filter_map(|entry| {
                let lower = entry.to_ascii_lowercase();
                if lower.starts_with("routine.") || lower.starts_with("command.") {
                    map.get(&lower)
                } else {
                    Some(entry.to_owned())
                }
            })
            .collect::<Vec<_>>()
            .join(", ")
    });
    for (key, value) in [
        (SettingKey::StartBand, band),
        (
            SettingKey::StartLockLayout,
            written(SettingKey::StartLockLayout),
        ),
    ] {
        let section = key.section().to_owned();
        let name = key.name().to_owned();
        match value {
            Some(value) => plan.operations.push(StoreOperation::SetKey {
                section,
                key: name,
                value,
            }),
            None if store.setting_text(key).is_some() => {
                plan.operations
                    .push(StoreOperation::RemoveKey { section, key: name });
            }
            None => continue,
        }
        plan.settings += 1;
    }
}
