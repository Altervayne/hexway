//! A setup file's records, imported with fresh ids. Commands come first, so a
//! routine naming one can be matched: a command the person already has (the
//! same fingerprint and name) is used instead of a copy, then the same for a
//! routine whose steps name the commands as mapped. Every reference is
//! rewritten through the ids drawn here; one that names nothing the file
//! holds takes what holds it out, and is never looked up in the person's
//! own records. A picture the file carries whole comes along under its own
//! content name; one that does not leaves its record its app's icon. A key
//! its record's class does not know is left out and counted. Every
//! command and routine imported is marked as imported, which its first ask
//! says, and what it runs is listed for the preview.

// -- Std Imports --
use std::collections::{HashMap, HashSet};

// -- Crate Imports --
use super::import::{ImportContext, ImportPlan, ImportRun, LeftOut};
use super::import_chords::ChordScreen;
use super::import_pictures::plan_pictures;
use super::{BundlePart, record_part};
use crate::config::diagnostic::DiagnosticKind;
use crate::config::images::{image_reference, image_reference_text, names_image_kind};
use crate::config::ini::{IniDocument, IniSection};
use crate::config::records::{RecordClass, record_class_of};
use crate::config::settings::{SettingsStore, StoreOperation};
use crate::config::start::{IdDrawer, without_direction_marks};

/// The look keys a picture brings, which stay behind when it does.
const PICTURE_KEYS: [&str; 4] = ["icon", "icon_mode", "image_focus", "image_zoom"];
/// The key and value marking a record an import brought.
pub(super) const ORIGIN: (&str, &str) = ("origin", "import");

/// The ids drawn so far, and the pictures carried: a bundle record's section
/// (or a picture's name), in lower case, to what it is written as.
#[derive(Default)]
pub(super) struct Map {
    sections: HashMap<String, String>,
    pub(super) pictures: HashMap<String, String>,
    /// Each key its record's class does not know, by section and key in
    /// lower case: left out, never carried into `settings.ini` unreviewed.
    pub(super) unknown: HashSet<(String, String)>,
}

impl Map {
    pub(super) fn get(&self, section: &str) -> Option<String> {
        self.sections.get(&section.to_ascii_lowercase()).cloned()
    }

    pub(super) fn put(&mut self, from: &str, to: String) {
        self.sections.insert(from.to_ascii_lowercase(), to);
    }
}

/// A section's keys as lines, its picture renamed or left behind with its
/// look keys, its name, label or text without direction marks, `rewrite` applied to each value; `None` when `rewrite`
/// refuses one.
pub(super) fn lines_of(
    section: &IniSection,
    header: &str,
    map: &Map,
    plan: &mut ImportPlan,
    rewrite: &dyn Fn(&str, &str) -> Option<Option<String>>,
) -> Option<Vec<String>> {
    // A reference whose name is no picture's is a picture the file lacks.
    let picture = section
        .entry("icon")
        .filter(|entry| names_image_kind(&entry.value))
        .map(|entry| image_reference(&entry.value).unwrap_or_default().to_owned());
    let carried = picture
        .as_ref()
        .and_then(|picture| map.pictures.get(picture));
    let mut lines = vec![format!("[{header}]")];
    let name = section.name.to_ascii_lowercase();
    for entry in section.entries() {
        let key = entry.key.to_ascii_lowercase();
        if key == ORIGIN.0 {
            continue;
        }
        if map.unknown.contains(&(name.clone(), key.clone())) {
            plan.leave_out(LeftOut::NotCarried, 1);
            continue;
        }
        if picture.is_some() && carried.is_none() && PICTURE_KEYS.contains(&key.as_str()) {
            continue;
        }
        let value = match (key.as_str(), carried) {
            ("icon", Some(name)) => Some(image_reference_text(name)),
            ("name" | "label" | "text", _) => rewrite(&key, &without_direction_marks(entry.value.trim()))?,
            _ => rewrite(&key, entry.value.trim())?,
        };
        if let Some(value) = value {
            lines.push(format!("{key} = {value}"));
        }
    }
    if picture.is_some() && carried.is_none() {
        plan.leave_out(LeftOut::Pictures, 1);
    }
    Some(lines)
}

pub(super) fn insert(section: &str, lines: Vec<String>) -> StoreOperation {
    StoreOperation::InsertRecord {
        section: section.to_owned(),
        lines,
        after: None,
    }
}

/// `lines` marked as an import's.
pub(super) fn marked(mut lines: Vec<String>) -> Vec<String> {
    lines.push(format!("{} = {}", ORIGIN.0, ORIGIN.1));
    lines
}

/// The screen a stub in the file names, as a step writes it: its position.
pub(super) fn stub_position(document: &IniDocument, section: &str) -> Option<String> {
    let stub = document.section(section)?;
    Some(stub.entry("position")?.value.trim().to_ascii_lowercase())
}

/// Plan every record of the file.
pub(super) fn plan_records(
    store: &SettingsStore,
    bytes: &[u8],
    document: &IniDocument,
    parts: &[BundlePart],
    (context, chords): (ImportContext<'_>, &mut ChordScreen),
    plan: &mut ImportPlan,
) {
    let mut diagnostics = Vec::new();
    let Ok(bundle) = SettingsStore::from_bytes(Some(bytes), &mut diagnostics) else {
        return;
    };
    let mut ids = IdDrawer::new(context.source, store.start().span_names(), context.held_ids);
    let mut map = Map::default();
    for diagnostic in diagnostics {
        if let DiagnosticKind::UnknownKey { section, key } = diagnostic.kind {
            let unknown = (section.to_ascii_lowercase(), key.to_ascii_lowercase());
            map.unknown.insert(unknown);
        }
    }
    let takes = |part| parts.contains(&part);
    let records_wanted = takes(BundlePart::Start) || takes(BundlePart::Commands);
    for section in document.sections() {
        let name = section.name.to_ascii_lowercase();
        let carried = match record_class_of(&name) {
            Some(RecordClass::HiddenApp) => false,
            Some(_) => record_part(&name).is_some_and(|part| {
                takes(part)
                    && matches!(
                        part,
                        BundlePart::Start | BundlePart::Commands | BundlePart::Bar | BundlePart::Look
                    )
            }),
            None => {
                name == "export"
                    || name.starts_with("image.")
                    || name.starts_with("screen.")
                    || (!name.contains('.') && known_singleton(&name))
            }
        };
        if !carried {
            plan.leave_out(LeftOut::NotCarried, 1);
        }
    }
    plan_pictures(document, &mut map, plan);
    if takes(BundlePart::Look) {
        super::import_look::follow_start_button_picture(&map, plan);
    }
    if takes(BundlePart::Bar) {
        super::import_tiles::plan_pins((store, context.healed), document, &mut ids, &map, plan);
        super::import_tray::plan_tray_icons(store, (&bundle, document), &mut ids, &map, plan);
    }
    if takes(BundlePart::Look) {
        super::import_look::plan_presets(document, &mut ids, &mut map, plan);
        super::import_look::plan_app_icons(store, (&bundle, document), &mut ids, &map, plan);
    }
    if !records_wanted {
        return;
    }
    plan_commands(store, document, &bundle, &mut ids, &mut map, plan);
    super::import_routines::plan_routines(
        store,
        document,
        &bundle,
        (&mut ids, chords),
        &mut map,
        plan,
    );
    if takes(BundlePart::Commands) {
        super::import_ring::plan_ring((store, context.healed), (&bundle, document), &mut ids, &map, plan);
    }
    if takes(BundlePart::Start) {
        super::import_layout::plan_layout((store, context.healed), document, context.mode, &mut ids, &mut map, plan);
        super::import_layout::plan_terminal(store, document, &map, plan);
        super::import_side::plan_side(store, document, (&map, context.mode), plan);
    }
}

/// Whether `name` is a section of settings keys a setup carries.
fn known_singleton(name: &str) -> bool {
    crate::config::look::SettingKey::ALL
        .iter()
        .any(|key| key.section() == name)
}

/// The file's commands, each matched to the person's or added fresh.
fn plan_commands(
    store: &SettingsStore,
    document: &IniDocument,
    bundle: &SettingsStore,
    ids: &mut IdDrawer<'_>,
    map: &mut Map,
    plan: &mut ImportPlan,
) {
    let existing = store.start().commands();
    let read: HashMap<&str, _> = bundle
        .start()
        .commands()
        .iter()
        .map(|command| (command.id.as_str(), command))
        .collect();
    for section in document.sections() {
        let lower = section.name.to_ascii_lowercase();
        let Some(id) = lower.strip_prefix("command.") else {
            continue;
        };
        let Some(record) = read.get(id) else {
            plan.leave_out(LeftOut::Unresolved, 1);
            continue;
        };
        let same = existing
            .iter()
            .find(|held| held.fingerprint == record.fingerprint && held.name == without_direction_marks(&record.name));
        if let Some(same) = same {
            map.put(&lower, format!("command.{}", same.id));
            continue;
        }
        let fresh = format!("command.{}", ids.draw());
        if let Some(lines) = lines_of(section, &fresh, map, plan, &|_, value| {
            Some(Some(value.to_owned()))
        }) {
            plan.operations.push(insert(&fresh, marked(lines)));
            map.put(&lower, fresh);
            plan.commands += 1;
            let asks = record.run.needs_trust() || record.ask_first || record.run.is_destructive();
            plan.runs.push(ImportRun { run: record.run.clone(), asks });
        }
    }
}
