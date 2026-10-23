//! A setup file's side panel: its side and its items, each set only when the
//! file has it and its pages replace the person's, so adding pages, or a
//! file made before the side panel (or one that leaves it out), never takes
//! away the person's. A file with no `side_items` but the
//! retired `band` brings the band as the panel reads it. Every quick command
//! or routine an item names comes as the import mapped it; one the import
//! did not bring is left out and counted, as is what passes an edit's
//! limits. The items are written as parsed, never as the file spells them,
//! and the write takes the retired `band` out.

// -- Crate Imports --
use super::import::{ImportMode, ImportPlan, LeftOut};
use super::import_records::Map;
use crate::config::ini::IniDocument;
use crate::config::look::{BandEntry, ICON_ROW_CAP, KEY_BAND, PanelSide, SIDE_ITEMS_CAP, SettingKey, SideItem};
use crate::config::settings::{Edit, SettingsStore};

/// Plan the file's side and items into `plan`: only when its pages replace
/// the person's, as the band was; adding pages leaves the panel alone.
pub(super) fn plan_side(store: &SettingsStore, document: &IniDocument, (map, mode): (&Map, ImportMode), plan: &mut ImportPlan) {
    if mode != ImportMode::ReplacePages {
        return;
    }
    let written = |name: &str| {
        document
            .section(SettingKey::StartSide.section())
            .and_then(|section| section.entry(name))
            .map(|entry| entry.value.trim().to_owned())
            .filter(|value| !value.is_empty())
    };
    let side = written(SettingKey::StartSide.name()).and_then(|value| PanelSide::parse(&value).ok());
    if let Some(side) = side.filter(|side| store.setting_text(SettingKey::StartSide).as_deref() != Some(side.token())) {
        plan.operations.push(Edit::StartSide(side).operation());
        plan.settings += 1;
    }
    let items = match (written(SettingKey::StartSideItems.name()), written(KEY_BAND)) {
        (Some(value), _) => SideItem::parse_list(&value),
        (None, Some(band)) => {
            let entries: Vec<BandEntry> = band
                .split(',')
                .filter(|entry| !entry.trim().is_empty())
                .map(|entry| BandEntry::parse(entry).unwrap_or_else(|| BandEntry::Unreadable(entry.trim().to_owned())))
                .collect();
            SideItem::from_band(&entries)
        }
        (None, None) => return,
    };
    let (items, unresolved, over) = mapped(items, map);
    if unresolved > 0 {
        plan.leave_out(LeftOut::Unresolved, unresolved);
    }
    if over > 0 {
        plan.leave_out(LeftOut::NotCarried, over);
    }
    if store.setting_text(SettingKey::StartSideItems).as_deref() == Some(SideItem::list_text(&items).as_str()) {
        return;
    }
    plan.operations.extend(Edit::SideItems(items).operations());
    plan.settings += 1;
}

/// The items with each quick command and routine as the import mapped it,
/// held within an edit's limits, and how many entries were left out for
/// naming what the import did not bring, and for the limits.
fn mapped(items: Vec<SideItem>, map: &Map) -> (Vec<SideItem>, usize, usize) {
    let mut unresolved = 0;
    let mut over = 0;
    let mut entry = |entry: BandEntry| -> Option<BandEntry> {
        let section = match &entry {
            BandEntry::Command(id) => format!("command.{id}"),
            BandEntry::Routine(id) => format!("routine.{id}"),
            _ => return Some(entry),
        };
        let found = map.get(&section).and_then(|to| BandEntry::parse(&to));
        unresolved += usize::from(found.is_none());
        found
    };
    let mut kept: Vec<SideItem> = Vec::new();
    for item in items {
        let item = match item {
            SideItem::Action(held) => entry(held).map(SideItem::Action),
            SideItem::Icons(entries) => {
                let mut row: Vec<BandEntry> = entries.into_iter().filter_map(&mut entry).collect();
                over += row.len().saturating_sub(ICON_ROW_CAP);
                row.truncate(ICON_ROW_CAP);
                Some(SideItem::Icons(row))
            }
            other => Some(other),
        };
        match item {
            Some(item) if kept.len() < SIDE_ITEMS_CAP => kept.push(item),
            Some(item) => over += item.entries().len().max(1),
            None => {}
        }
    }
    (kept, unresolved, over)
}

/// A side panel's last write, for its tests: what `side_items` holds after
/// the plan.
#[cfg(test)]
pub(super) fn planned_side_items(plan: &ImportPlan) -> Option<String> {
    plan.operations.iter().find_map(|operation| match operation {
        crate::config::settings::StoreOperation::SetKey { key, value, .. } if key == "side_items" => Some(value.clone()),
        _ => None,
    })
}
