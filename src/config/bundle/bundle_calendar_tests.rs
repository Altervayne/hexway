//! Calendar files and a setup file: an export never carries the paths, and
//! an import, with or without a `[calendar]` section of its own, never sets
//! or removes the person's.

// -- Crate Imports --
use super::bundle_hostile_tests::{applied, import_with};
use super::{BundlePart, ImportMode, export_bundle};
use crate::config::store_from_text;

const MINE: &str = "[calendar]\nfile_1 = C:\\Users\\Lena\\work.ics\nfile_3 = D:\\team.ics\n\
                    [clock]\nseconds = false\n";

fn files(text: &str) -> Vec<Option<String>> {
    store_from_text(text).look().calendar.files.to_vec()
}

#[test]
fn an_export_never_carries_the_calendar_files() {
    let store = store_from_text(MINE);
    let plan = export_bundle(&store, &BundlePart::ALL, &[], Some(r"C:\Users\Lena"), "2026-10-11T10:00:00Z");
    assert!(plan.text.contains("[clock]"), "{}", plan.text);
    assert!(!plan.text.contains("calendar"), "{}", plan.text);
    assert!(!plan.text.contains("work.ics") && !plan.text.contains("team.ics"));
}

#[test]
fn an_import_never_sets_or_removes_the_calendar_files() {
    let store = store_from_text(MINE);
    let before = files(MINE);
    for bundle in [
        "[export]\nschema = 1\nparts = bar\n[clock]\nseconds = true\n",
        "[export]\nschema = 1\nparts = bar\n[clock]\nseconds = true\n\
         [calendar]\nfile_1 = E:\\theirs.ics\nfile_2 = E:\\more.ics\n",
    ] {
        let plan = import_with(&store, bundle, &[], ImportMode::AddPages);
        let after = applied(&store, &plan);
        assert_eq!(after.look().clock_seconds, Some(true), "the part came in");
        assert_eq!(after.look().calendar.files.to_vec(), before);
    }
}
