//! Writing a setup file: the `[export]` header, each chosen part's keys and
//! records as written, and what a record names pulled along (a tile's
//! routine and commands, a routine's steps, a step's command). A hive is
//! pulled only when Hives is chosen: otherwise a routine that brings one
//! forward stays out whole, with the tiles that run it, and is listed, so no
//! hive's windows or titles ever leave in its place. Screens a record names
//! travel as stubs holding their position alone, never a device path or a
//! serial. A `config.ini` launcher's tile travels as the path it opens.
//! Trust, launch history and where a tile came from never travel. A picture
//! is named only by a name the images folder could hold; its bytes are
//! added by whoever reads its file. Window titles, links to files on this PC
//! and arguments naming the person's folder are listed for the review.

// -- Std Imports --
use std::collections::{HashMap, HashSet};

// -- Crate Imports --
use super::base64::encode_base64;
use super::paths::portable_value;
use super::ring_opens::{RingOpens, ring_opens};
use super::{BUNDLE_SCHEMA, BundlePart, key_part, record_part};
use crate::config::config_file::LauncherEntry;
use crate::config::images::{image_reference, names_image_kind};
use crate::config::look::SettingKey;
use crate::config::ring::{KEY_RING_SLOTS, SECTION_QUICK_RING};
use crate::config::settings::SettingsStore;
use crate::config::start::{Runnable, StepRun};

/// Keys that never travel.
const LEFT_OUT: [&str; 2] = ["migrated_from", "origin"];

/// A setup file before its pictures, the pictures it names by file, what it
/// runs for the review to show in full, what else personal it carries, and
/// the routines it leaves out, by name, for bringing a hive forward while
/// hives stay.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ExportPlan {
    pub text: String,
    pub images: Vec<String>,
    pub runs: Vec<Runnable>,
    /// What each quick ring item opens, as the file has it.
    pub ring: Vec<RingOpens>,
    pub personal: Vec<Personal>,
    pub left_out: Vec<String>,
}

/// Something personal a setup file carries beyond what it runs, for the
/// review to list as written.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Personal {
    /// A window title a matcher or a hive member names.
    Title(String),
    /// A link to a file on this PC.
    FileLink(String),
    /// An argument naming the person's own folder, which is never rewritten.
    ProfileArgument(String),
}

/// What `key` set to `value` carries that is personal, with `profile` the
/// person's own folder.
fn personal_of(key: &str, value: &str, profile: Option<&str>) -> Option<Personal> {
    let lower = value.to_ascii_lowercase();
    let in_profile = profile
        .map(|profile| profile.trim_end_matches(['\\', '/']).to_ascii_lowercase())
        .is_some_and(|profile| !profile.is_empty() && lower.contains(&profile));
    match key {
        "title" => Some(Personal::Title(value.to_owned())),
        "target" if lower.starts_with("url:file:") || (lower.starts_with("url:") && in_profile) => {
            Some(Personal::FileLink(value.to_owned()))
        }
        _ if key.starts_with("argument.") && in_profile => {
            Some(Personal::ProfileArgument(value.to_owned()))
        }
        _ => None,
    }
}

type Record = (String, Vec<(String, String)>);

/// The section a key's value names, when it names a routine, a command or
/// a hive.
fn named_record(key: &str, value: &str) -> Option<String> {
    let named = value.trim().to_ascii_lowercase();
    let names = matches!(key, "target" | "rebuild")
        && ["routine.", "command.", "hive."]
            .iter()
            .any(|class| named.starts_with(class));
    names.then_some(named)
}

/// The records of `store` that `parts` take, with what they name, and the
/// routines left out for naming a hive while hives stay.
fn chosen_records(store: &SettingsStore, parts: &[BundlePart]) -> (Vec<Record>, HashSet<String>) {
    let all = store.record_keys(&|name| record_part(name).is_some());
    let hives = parts.contains(&BundlePart::Hives);
    let mut children: HashMap<String, Vec<String>> = HashMap::new();
    let mut naming_hive: HashSet<String> = HashSet::new();
    for (name, keys) in &all {
        let mut owner = name.splitn(3, '.');
        let (class, parent) = (owner.next().unwrap_or_default(), owner.next());
        if let (true, Some(parent)) = (
            matches!(class, "routine_step" | "hive_member" | "hive_arrangement"),
            parent,
        ) {
            let owner_class = if class == "routine_step" {
                "routine"
            } else {
                "hive"
            };
            children
                .entry(format!("{owner_class}.{parent}"))
                .or_default()
                .push(name.clone());
            let brings_hive = keys.iter().any(|(key, value)| {
                named_record(key, value).is_some_and(|named| named.starts_with("hive."))
            });
            if class == "routine_step" && brings_hive && !hives {
                naming_hive.insert(format!("routine.{parent}"));
            }
        }
    }
    let keys_of: HashMap<&str, &[(String, String)]> = all
        .iter()
        .map(|(name, keys)| (name.as_str(), keys.as_slice()))
        .collect();
    let mut chosen: HashSet<String> = all
        .iter()
        .filter(|(name, _)| record_part(name).is_some_and(|part| parts.contains(&part)))
        .map(|(name, _)| name.clone())
        .filter(|name| !naming_hive.contains(name))
        .collect();
    let mut fresh: Vec<String> = chosen.iter().cloned().collect();
    while let Some(name) = fresh.pop() {
        let keys = keys_of.get(name.as_str()).copied().unwrap_or_default();
        let mut pulled: Vec<String> = keys
            .iter()
            .filter_map(|(key, value)| named_record(key, value))
            .filter(|named| hives || !named.starts_with("hive."))
            .filter(|named| !naming_hive.contains(named))
            .collect();
        pulled.extend(children.get(&name).cloned().unwrap_or_default());
        for name in pulled {
            if keys_of.contains_key(name.as_str()) && chosen.insert(name.clone()) {
                fresh.push(name);
            }
        }
    }
    let left_out_step = |name: &str| {
        naming_hive
            .iter()
            .any(|routine| name.starts_with(&format!("routine_step.{}.", &routine[8..])))
    };
    let runs_left_out = |keys: &[(String, String)]| {
        keys.iter().any(|(key, value)| {
            key == "target" && naming_hive.contains(&value.trim().to_ascii_lowercase())
        })
    };
    let records = all
        .into_iter()
        .filter(|(name, keys)| {
            chosen.contains(name)
                && !name.starts_with("screen.")
                && !left_out_step(name)
                && !runs_left_out(keys)
        })
        .collect();
    (records, naming_hive)
}

/// The setup file `parts` of `store` make: `launchers` are `config.ini`'s,
/// `profile` the folder written as `%USERPROFILE%`, `stamp` when it was made.
pub fn export_bundle(
    store: &SettingsStore,
    parts: &[BundlePart],
    launchers: &[LauncherEntry],
    profile: Option<&str>,
    stamp: &str,
) -> ExportPlan {
    let tokens: Vec<&str> = parts.iter().map(|part| part.token()).collect();
    let mut text = format!(
        "; Hexway setup, exported {stamp}. Import it in Hexway: Settings, Setup, Import setup.\n\n\
         [export]\nschema = {BUNDLE_SCHEMA}\nparts = {}\nexported = {stamp}\n",
        tokens.join(", ")
    );
    let mut section = "";
    let mut images: Vec<String> = Vec::new();
    for key in SettingKey::ALL {
        let taken = key_part(key).is_some_and(|part| parts.contains(&part));
        let Some(value) = store.setting_text(key).filter(|_| taken) else {
            continue;
        };
        if let Some(image) = image_reference(&value) {
            images.push(image.to_owned());
        }
        if section != key.section() {
            section = key.section();
            text.push_str(&format!("\n[{section}]\n"));
        }
        text.push_str(&format!("{} = {value}\n", key.name()));
    }
    // The free slots that end the ring go with its items.
    let (slots, header) = (store.ring().count(None), format!("\n[{SECTION_QUICK_RING}]\n"));
    if parts.contains(&BundlePart::Commands) && store.ring().items().last().is_some_and(|item| item.slot < slots) {
        if !text.contains(&header) {
            text.push_str(&header);
        }
        text = text.replacen(&header, &format!("{header}{KEY_RING_SLOTS} = {slots}\n"), 1);
    }
    let hives = parts.contains(&BundlePart::Hives);
    let (records, naming_hive) = chosen_records(store, parts);
    let mut screens: Vec<String> = Vec::new();
    let mut personal: Vec<Personal> = Vec::new();
    for (name, keys) in &records {
        text.push_str(&format!("\n[{name}]\n"));
        let launcher = keys.iter().find_map(|(key, value)| {
            let section = value.strip_prefix("config:").filter(|_| key == "target")?;
            launchers
                .iter()
                .find(|launcher| launcher.section_name.eq_ignore_ascii_case(section))
        });
        let has_label = keys.iter().any(|(key, _)| key == "label");
        for (key, value) in keys {
            if LEFT_OUT.contains(&key.as_str()) || (key == "member" && !hives) {
                continue;
            }
            let value = match (key.as_str(), launcher) {
                ("target", Some(launcher)) => format!("path:{}", launcher.target),
                _ => portable_value(key, value, profile),
            };
            let names_picture = key == "icon" || key == "start_button_icon";
            if names_picture && names_image_kind(&value) {
                let Some(image) = image_reference(&value) else {
                    continue;
                };
                images.push(image.to_owned());
            }
            personal.extend(personal_of(key, &value, profile));
            if key == "screen" && value.to_ascii_lowercase().starts_with("screen.") {
                screens.push(value.to_ascii_lowercase());
            }
            text.push_str(&format!("{key} = {value}\n"));
        }
        if let (Some(launcher), false) = (launcher, has_label) {
            text.push_str(&format!("label = {}\n", launcher.label));
        }
    }
    let positions = store.record_keys(&|name| {
        screens
            .iter()
            .any(|screen| screen == &name.to_ascii_lowercase())
    });
    for (name, keys) in positions {
        if let Some((_, position)) = keys.iter().find(|(key, _)| key == "position") {
            text.push_str(&format!("\n[{name}]\nposition = {position}\n"));
        }
    }
    images.sort();
    images.dedup();
    let exported: HashSet<&str> = records.iter().map(|(name, _)| name.as_str()).collect();
    let start = store.start();
    let mut runs: Vec<Runnable> = start
        .commands()
        .iter()
        .filter(|command| exported.contains(format!("command.{}", command.id).as_str()))
        .map(|command| command.run.clone())
        .collect();
    let mut left_out = Vec::new();
    for routine in start.routines() {
        let section = format!("routine.{}", routine.id);
        if naming_hive.contains(&section) {
            left_out.push(routine.name.clone());
        } else if exported.contains(section.as_str()) {
            runs.extend(routine.steps.iter().filter_map(|step| match &step.run {
                StepRun::Do(run) => Some(run.clone()),
                _ => None,
            }));
        }
    }
    let written = SettingsStore::from_bytes(Some(text.as_bytes()), &mut Vec::new());
    let ring = written.map_or_else(|_| Vec::new(), |written| ring_opens(&written, store.hives(), &|_| true));
    ExportPlan {
        text,
        images,
        runs,
        ring,
        personal,
        left_out,
    }
}

/// A picture's record: its decoded length and its bytes as base64. `name`
/// is its file name in the pictures folder.
pub fn image_record(name: &str, bytes: &[u8]) -> String {
    let stem = name.strip_suffix(".png").unwrap_or(name);
    format!(
        "\n[image.{stem}]\nbytes = {}\ndata = {}\n",
        bytes.len(),
        encode_base64(bytes)
    )
}
