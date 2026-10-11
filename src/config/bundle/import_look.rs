//! A setup file's Look records. Its presets are each added with a fresh id,
//! never matched to the person's: a preset is a stored copy of a look, so two
//! with one name are two looks. A Start button picture the file carries whole
//! comes along under its content name; one it does not leaves the preset the
//! mark. The Look part's choice of a preset follows it to its fresh id, and a
//! choice naming a preset the file does not hold stays out, never looked up
//! in the person's file. Its icons for apps come in with fresh ids too, except
//! for an app the person already chose an icon for: theirs stays.

// -- Crate Imports --
use super::import::{ImportPlan, LeftOut};
use super::import_records::{Map, insert, lines_of};
use crate::config::images::{image_reference, image_reference_text, names_image_kind};
use crate::config::ini::IniDocument;
use crate::config::look::PRESET_PREFIX;
use crate::config::settings::{SettingsStore, StoreOperation};
use crate::config::start::{IdDrawer, app_icon_for};

/// The key a preset names its Start button picture by.
const START_BUTTON_ICON: &str = "start_button_icon";

/// Plan every preset of the file, then point the Look part's choice of one at
/// its fresh id.
pub(super) fn plan_presets(
    document: &IniDocument,
    ids: &mut IdDrawer<'_>,
    map: &mut Map,
    plan: &mut ImportPlan,
) {
    for section in document.sections() {
        let lower = section.name.to_ascii_lowercase();
        if !lower.starts_with(PRESET_PREFIX) {
            continue;
        }
        let fresh = format!("{PRESET_PREFIX}{}", ids.draw());
        let pictures = &map.pictures;
        let rewrite = |key: &str, value: &str| -> Option<Option<String>> {
            if key != START_BUTTON_ICON || !names_image_kind(value) {
                return Some(Some(value.to_owned()));
            }
            let carried = image_reference(value).and_then(|name| pictures.get(name));
            Some(carried.map(|carried| image_reference_text(carried)))
        };
        let Some(lines) = lines_of(section, &fresh, map, plan, &rewrite) else {
            continue;
        };
        let picture_left = section
            .entry(START_BUTTON_ICON)
            .filter(|entry| names_image_kind(&entry.value))
            .is_some_and(|entry| image_reference(&entry.value).is_none_or(|name| !map.pictures.contains_key(name)));
        if picture_left {
            plan.leave_out(LeftOut::Pictures, 1);
        }
        plan.operations.push(insert(&fresh, lines));
        map.put(&lower, fresh);
        plan.presets += 1;
    }
    follow_chosen_preset(map, plan);
}

/// The file's icons for apps, each with a fresh id, but for an app the
/// person's file already holds an icon for.
pub(super) fn plan_app_icons(
    store: &SettingsStore,
    (bundle, document): (&SettingsStore, &IniDocument),
    ids: &mut IdDrawer<'_>,
    map: &Map,
    plan: &mut ImportPlan,
) {
    for icon in bundle.start().app_icons() {
        if app_icon_for(store.start().app_icons(), &icon.target).is_some() {
            plan.leave_out(LeftOut::AlreadyThere, 1);
            continue;
        }
        let Some(section) = document
            .sections()
            .iter()
            .find(|section| section.name.eq_ignore_ascii_case(&icon.record))
        else {
            continue;
        };
        let fresh = format!("app_icon.{}", ids.draw());
        let keep = |_: &str, value: &str| Some(Some(value.to_owned()));
        if let Some(lines) = lines_of(section, &fresh, map, plan, &keep) {
            plan.operations.push(insert(&fresh, lines));
            plan.app_icons += 1;
        }
    }
}

/// The Look part's `[look] start_button_icon`, when it names a picture: the
/// one the file carries whole, under its stored name, else left out, as a
/// preset's is, so the button keeps the mark rather than a missing picture.
pub(super) fn follow_start_button_picture(map: &Map, plan: &mut ImportPlan) {
    let place = plan.operations.iter().position(|operation| {
        matches!(
            operation,
            StoreOperation::SetKey { section, key, value }
                if section == "look" && key == START_BUTTON_ICON && names_image_kind(value)
        )
    });
    let Some(place) = place else {
        return;
    };
    let StoreOperation::SetKey { value, .. } = &mut plan.operations[place] else {
        return;
    };
    match image_reference(value).and_then(|name| map.pictures.get(name)) {
        Some(carried) => *value = image_reference_text(carried),
        None => {
            plan.operations.remove(place);
            plan.settings = plan.settings.saturating_sub(1);
            plan.leave_out(LeftOut::Pictures, 1);
        }
    }
}

/// The Look part's `[look] preset`, when it names one of the file's presets,
/// pointed at that preset's fresh id; when it names one the file does not
/// hold, left out.
fn follow_chosen_preset(map: &Map, plan: &mut ImportPlan) {
    let place = plan.operations.iter().position(|operation| {
        matches!(
            operation,
            StoreOperation::SetKey { section, key, value }
                if section == "look" && key == "preset"
                    && value.to_ascii_lowercase().starts_with(PRESET_PREFIX)
        )
    });
    let Some(place) = place else {
        return;
    };
    let StoreOperation::SetKey { value, .. } = &mut plan.operations[place] else {
        return;
    };
    match map.get(value) {
        Some(fresh) => *value = fresh,
        None => {
            plan.operations.remove(place);
            plan.settings = plan.settings.saturating_sub(1);
            plan.leave_out(LeftOut::Unresolved, 1);
        }
    }
}
