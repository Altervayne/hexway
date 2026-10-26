//! A key read under an older name in a setup file: an export carries an
//! untouched older-name value under the new name, and an older bundle's
//! value imports, never read as absent and never taking the person's away.

use super::bundle_hostile_tests::{applied, import_with};
use super::{BundlePart, ImportMode, export_bundle};
use crate::config::{CentredMediaPlace, SettingKey, store_from_text};

const HEAD: &str = "[export]\nschema = 1\nparts = bar\n";

#[test]
fn an_export_carries_an_older_name_s_value_under_the_new_name() {
    let store = store_from_text("[media]\nplace_centred = end\n");
    let plan = export_bundle(&store, &[BundlePart::Bar], &[], None, "2026-10-26");
    assert!(plan.text.contains("place_centered = end"), "{}", plan.text);
    assert!(!plan.text.contains("place_centred"), "{}", plan.text);
    let beside = store_from_text("[media]\nplace_centred = middle\nplace_centered = end\n");
    let plan = export_bundle(&beside, &[BundlePart::Bar], &[], None, "2026-10-26");
    assert!(plan.text.contains("place_centered = end"), "an older name that does not read gives way: {}", plan.text);
}

#[test]
fn an_older_bundle_s_value_imports_and_takes_the_older_name_out() {
    let store = store_from_text("[media]\nplace_centred = left\n");
    let plan = import_with(&store, &format!("{HEAD}[media]\nplace_centred = end\n"), &[], ImportMode::AddPages);
    let after = applied(&store, &plan);
    assert_eq!(after.look().media.place_centred, Some(CentredMediaPlace::BarEnd));
    assert!(after.line_texts().iter().any(|line| line == "place_centered = end"), "{:?}", after.line_texts());
    assert!(!after.line_texts().iter().any(|line| line.starts_with("place_centred")), "{:?}", after.line_texts());
    let same = import_with(&store, &format!("{HEAD}[media]\ntitles = off\nplace_centred = left\n"), &[], ImportMode::AddPages);
    let kept = applied(&store, &same);
    assert_eq!(kept.setting_text(SettingKey::MediaPlaceCentred).as_deref(), Some("left"), "never read as absent");
}
