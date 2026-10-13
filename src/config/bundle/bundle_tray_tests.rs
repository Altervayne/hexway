//! Tray icon places in a setup file: they travel with the Bar part, their
//! programs written from the person's folder as `%USERPROFILE%`; an import
//! gives each a fresh record but for an icon the person already placed,
//! whose place stays theirs; a file past the 256 places is refused whole;
//! and no setup file carries the taskbar's replacement or its restore note,
//! either way.

use super::bundle_tests::import;
use super::{BundlePart, ImportRefusal, LeftOut, export_bundle};
use crate::config::store_from_text;

const STAMP: &str = "2026-10-12T00:00:00Z";
const PROFILE: &str = r"C:\Users\Fake";

#[test]
fn tray_places_travel_with_the_bar_and_name_the_profile_portably() {
    let store = store_from_text(&format!(
        "[tray_icon.a]\napp = path:{PROFILE}\\AppData\\Local\\Discord\\app-1.0.9165\\Discord.exe\nuid = 1\nplace = bar\norder = 1\n\n\
         [tray_icon.b]\nguid = {{7820AE78-23E3-4229-82C1-E41CB67D5B9C}}\nplace = hidden\n"
    ));
    let plan = export_bundle(&store, &[BundlePart::Bar], &[], Some(PROFILE), STAMP);
    assert!(plan.text.contains("[tray_icon.a]") && plan.text.contains("[tray_icon.b]"), "{}", plan.text);
    assert!(plan.text.contains(r"app = path:%USERPROFILE%\AppData\Local\Discord"), "{}", plan.text);
    assert!(!plan.text.to_ascii_lowercase().contains(&PROFILE.to_ascii_lowercase()), "{}", plan.text);
    let look_only = export_bundle(&store, &[BundlePart::Look], &[], Some(PROFILE), STAMP);
    assert!(!look_only.text.contains("tray_icon"), "the Look part carries no tray place");
}

#[test]
fn an_import_adds_fresh_places_and_keeps_the_person_s_own() {
    let file = store_from_text(
        "[tray_icon.a]\napp = path:C:\\Apps\\Chat.exe\nuid = 1\nplace = bar\norder = 1\n\n\
         [tray_icon.b]\napp = path:C:\\Apps\\Sync.exe\nuid = 2\nplace = hidden\n",
    );
    let plan = export_bundle(&file, &[BundlePart::Bar], &[], None, STAMP);
    let mine = store_from_text("[tray_icon.z]\napp = path:c:/apps/chat.EXE\nuid = 1\nplace = hidden\n");
    let imported = import(&mine, plan.text.as_bytes(), 0x5000, &[]).expect("an import");
    assert_eq!(imported.tray_icons, 1);
    assert!(imported.left_out.iter().any(|left| matches!(left, LeftOut::AlreadyThere(_))));
    let after = super::bundle_hostile_tests::applied(&mine, &imported);
    let records = after.tray_icons();
    assert_eq!(records.len(), 2);
    assert_eq!(records[0].id, "z", "the person's own place stays");
    assert_eq!(records[0].place, Some(crate::config::TrayPlace::Hidden));
    assert!(records[1].id != "b", "the file's record comes with a fresh id");
}

#[test]
fn a_file_with_more_than_two_hundred_and_fifty_six_tray_places_is_refused_whole() {
    let mut text = String::from("[export]\nschema = 1\nparts = bar\n");
    for index in 0..257 {
        text.push_str(&format!("[tray_icon.t{index}]\napp = path:C:\\T{index}.exe\nuid = 1\nplace = bar\n"));
    }
    let limit = super::RECORD_LIMITS.iter().position(|(class, _)| *class == "tray_icon").expect("a limit");
    assert_eq!(import(&store_from_text(""), text.as_bytes(), 0, &[]).err(), Some(ImportRefusal::TooMany(limit, 256)));
}

#[test]
fn no_setup_file_ever_carries_the_taskbar_s_replacement() {
    let text = "[export]\nschema = 1\nparts = bar, look, keyboard\n\
                [shell]\nreplace = kept\ninstallation = 5d1f0c8a93b7e214\n\
                [restore]\nheld = yes\n";
    let mine = store_from_text("");
    let plan = import(&mine, text.as_bytes(), 0, &[]).expect("an import");
    let after = super::bundle_hostile_tests::applied(&mine, &plan);
    let written = after.line_texts().join("\n").to_ascii_lowercase();
    assert!(!written.contains("[shell]") && !written.contains("replace"), "{written}");
    assert!(!written.contains("[restore]") && !written.contains("held"), "{written}");
    let exported = export_bundle(&store_from_text("[shell]\nreplace = kept\n"), &[BundlePart::Bar], &[], None, STAMP);
    assert!(!exported.text.contains("[shell]"), "{}", exported.text);
}
