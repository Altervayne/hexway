//! The mode across a setup file: a Look import keeps the person's mode when
//! the file sets none, sets it when the file does, and carries the light
//! ground's colours like every other look key.

use super::bundle_tests::import;
use super::{BundlePart, export_bundle};
use crate::config::settings::StoreOperation;
use crate::config::{ColourMode, LightFamilyToken, LightSurfaceSetting, SettingsStore, store_from_text};

/// The setup file `source` exports with its Look part.
fn exported(source: &str) -> String {
    let store = store_from_text(source);
    export_bundle(&store, &[BundlePart::Look], &[], None, "2026-11-26T10:00:00Z").text
}

/// `target` after importing what `source` exports, and the plan's kept mode.
fn imported(source: &str, target: &str) -> (SettingsStore, bool) {
    let target = store_from_text(target);
    let plan = import(&target, exported(source).as_bytes(), 0x1000, &[]).expect("an import");
    let mode_removed = plan.operations.iter().any(|operation| {
        matches!(operation, StoreOperation::RemoveKey { key, .. } if key == "mode")
    });
    assert!(!mode_removed, "{:?}", plan.operations);
    let (after, _) = target.with_operations(&plan.operations).expect("it applies");
    (after, plan.kept_mode)
}

#[test]
fn a_look_import_without_a_mode_keeps_the_persons_and_says_so() {
    let (after, kept) = imported("[colors]\naccent = verdant\n", "[colors]\nmode = light\naccent = ion\n");
    assert_eq!(after.look().colour_mode, Some(ColourMode::Light));
    assert!(kept);
    let (after, kept) = imported("[colors]\naccent = verdant\n", "[colors]\naccent = ion\n");
    assert_eq!(after.look().colour_mode, None);
    assert!(!kept, "nothing set, nothing to keep");
}

#[test]
fn a_look_import_with_a_mode_sets_it() {
    let (after, kept) = imported("[colors]\nmode = dark\n", "[colors]\nmode = light\n");
    assert_eq!(after.look().colour_mode, Some(ColourMode::Dark));
    assert!(!kept);
}

#[test]
fn the_light_colours_round_trip_through_a_setup_file() {
    let source = "[colors]\nlight_surfaces = fog\nlight_text = #101010\n";
    assert!(exported(source).contains("light_surfaces = fog\nlight_text = #101010"));
    let (after, _) = imported(source, "[colors]\nlight_surfaces = daylight\n");
    let seeds = &after.look().colour_seeds;
    assert_eq!(seeds.light_surfaces, Some(LightSurfaceSetting::Family(LightFamilyToken::Fog)));
    assert_eq!(seeds.light_text.map(|text| text.canonical_text()).as_deref(), Some("#101010"));
    let (cleared, _) = imported("[colors]\naccent = ion\n", "[colors]\nlight_surfaces = daylight\n");
    assert_eq!(cleared.look().colour_seeds.light_surfaces, None, "replaced like every look key");
}
