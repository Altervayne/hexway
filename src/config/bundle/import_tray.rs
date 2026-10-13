//! A setup file's tray icon places: each comes in as a fresh record, with
//! its program's folder as the file writes it, except for an icon the
//! person already placed, whose place stays theirs.

// -- Crate Imports --
use super::import::{ImportPlan, LeftOut};
use super::import_records::{Map, insert, lines_of};
use crate::config::ini::IniDocument;
use crate::config::settings::SettingsStore;
use crate::config::start::IdDrawer;

/// Plan the file's tray icon records against the person's.
pub(super) fn plan_tray_icons(
    store: &SettingsStore,
    (bundle, document): (&SettingsStore, &IniDocument),
    ids: &mut IdDrawer<'_>,
    map: &Map,
    plan: &mut ImportPlan,
) {
    for record in bundle.tray_icons() {
        if store.tray_icons().iter().any(|held| held.same_icon(record)) {
            plan.leave_out(LeftOut::AlreadyThere, 1);
            continue;
        }
        let name = record.record_name();
        let Some(section) = document.sections().iter().find(|section| section.name.eq_ignore_ascii_case(&name)) else {
            continue;
        };
        let fresh = format!("tray_icon.{}", ids.draw());
        let keep = |_: &str, value: &str| Some(Some(value.to_owned()));
        if let Some(lines) = lines_of(section, &fresh, map, plan, &keep) {
            plan.operations.push(insert(&fresh, lines));
            plan.tray_icons += 1;
        }
    }
}
