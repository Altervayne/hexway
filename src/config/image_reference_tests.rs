//! A picture reference read in any case on every path: what shows a picture
//! (tile and app icons, the Start button in either file), what keeps it (the
//! sweep, over the live settings, a history and a backup), and what carries
//! it (export and import) all take `Image:` and `IMAGE:` for `image:`, and
//! every writer writes lower case.

use super::bundle::{BundlePart, ImportContext, ImportMode, export_bundle, image_record, import_bundle};
use super::images::{image_names_in, image_reference, image_reference_text};
use super::scratch::ScratchDirectory;
use super::start::{IdSource, TileIcon};
use super::held_images::rename_for_tests;
use super::{ConfigFile, KeepingRename, reload_config_file, remove_unused_images, store_from_text};
use std::time::{Duration, SystemTime};

const NAME: &str = "9f3c0a17e2b4d861.png";
const CASES: [&str; 4] = ["image:", "Image:", "IMAGE:", "iMaGe:"];

struct Counting(u64);

impl IdSource for Counting {
    fn next_value(&mut self) -> u64 {
        self.0 += 1;
        self.0
    }
}

#[test]
fn the_reference_reads_in_any_case_and_writes_in_lower_case() {
    for kind in CASES {
        assert_eq!(image_reference(&format!(" {kind}{NAME} ")), Some(NAME), "{kind}");
        let mut names = Vec::new();
        image_names_in(&format!("icon = {kind}{NAME}"), &mut names);
        assert_eq!(names, [NAME], "{kind}");
    }
    assert_eq!(image_reference("images:9f3c0a17e2b4d861.png"), None);
    assert_eq!(image_reference("Image:../9f3c0a17e2b4d861.png"), None);
    assert_eq!(image_reference_text(NAME), format!("image:{NAME}"));
}

#[test]
fn every_reader_shows_the_picture_whatever_the_case() {
    for kind in CASES {
        let store = store_from_text(&format!(
            "[look]\nstart_button = icon\nstart_button_icon = {kind}{NAME}\n\n\
             [page.p]\norder = 1\n[tile.t]\nparent = page.p\norder = 1\ntarget = app:x\nicon = {kind}{NAME}\n\n\
             [app_icon.a]\ntarget = app:y\nicon = {kind}{NAME}\n"
        ));
        let image = Some(TileIcon::Image(NAME.to_owned()));
        assert_eq!(store.look().start_button.icon, image, "{kind}");
        assert_eq!(store.start().app_icons()[0].icon, image.clone().expect("an icon"), "{kind}");
        let layout = super::resolve_start_layout(store.start(), &[]);
        let super::StartItem::Tile(tile) = &layout.pages[0].items[0] else {
            panic!("a tile");
        };
        assert_eq!(tile.appearance.icon, image, "{kind}");
        let config: ConfigFile =
            reload_config_file(Some(format!("[look]\nstart_button_icon = {kind}{NAME}\n").as_bytes()))
                .expect("config.ini reads");
        assert_eq!(config.look.start_button.icon, image, "{kind}");
    }
}

#[test]
fn the_sweep_keeps_a_picture_named_in_any_case_in_the_settings_a_history_or_a_backup() {
    for (index, kind) in CASES.iter().enumerate() {
        let scratch = ScratchDirectory::new(&format!("image-case-sweep-{index}"));
        let images = scratch.path.join("images");
        std::fs::create_dir_all(&images).unwrap();
        let file = images.join(NAME);
        std::fs::write(&file, b"picture").unwrap();
        let old = SystemTime::now() - Duration::from_secs(40 * 24 * 60 * 60);
        std::fs::File::options().write(true).open(&file).unwrap().set_modified(old).unwrap();
        let mut used = Vec::new();
        image_names_in(&format!("icon = {kind}{NAME}"), &mut used);
        let held = scratch.path.join("held");
        let now = (SystemTime::now(), rename_for_tests as KeepingRename);
        let sweep = remove_unused_images(&images, &held, (used, &[]), now).unwrap();
        assert!(sweep.moved.is_empty(), "{kind}");
        let backup = scratch.write("settings-1.ini", format!("[tile.t]\nicon = {kind}{NAME}\n").as_bytes());
        let sweep = remove_unused_images(&images, &held, (Vec::new(), &[backup]), now).unwrap();
        assert!(sweep.moved.is_empty(), "{kind}");
        assert!(file.exists(), "{kind}");
    }
}

#[test]
fn export_and_import_carry_the_picture_whatever_the_case() {
    for kind in CASES {
        let store = store_from_text(&format!(
            "[look]\nstart_button_icon = {kind}{NAME}\n\n\
             [page.p]\norder = 1\n[tile.t]\nparent = page.p\norder = 1\ntarget = app:x\nicon = {kind}{NAME}\n\n\
             [preset.p1]\nname = Night\nstart_button_icon = {kind}{NAME}\n"
        ));
        let parts = [BundlePart::Look, BundlePart::Start];
        let plan = export_bundle(&store, &parts, &[], None, "2026-10-10T00:00:00Z");
        assert_eq!(plan.images, [NAME], "{kind}");
        let text = format!("{}{}", plan.text, image_record(NAME, &png()));
        let context = ImportContext {
            source: &mut Counting(0x4000),
            held_ids: &[],
            chords: &[],
            mode: ImportMode::AddPages,
            healed: None,
        };
        let imported = import_bundle(&store_from_text(""), text.as_bytes(), context).expect("an import");
        assert_eq!(imported.left_out_count(), 0, "{kind}");
        let lines = format!("{:?}", imported.operations);
        let stored = super::images::image_name_of(&png());
        assert!(lines.contains(&format!("image:{stored}")), "{kind}: {lines}");
        assert!(!lines.contains(&format!("{kind}{NAME}")) || kind == "image:", "{kind}: {lines}");
    }
}

/// The smallest bytes a PNG signature check takes.
fn png() -> Vec<u8> {
    let mut bytes = vec![0x89, b'P', b'N', b'G', 0x0d, 0x0a, 0x1a, 0x0a];
    bytes.extend_from_slice(b"rest");
    bytes
}
