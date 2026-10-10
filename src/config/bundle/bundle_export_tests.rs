//! An export at its most careful: only the parts chosen, never a hive's
//! windows or titles in a routine's place, pictures named only as the images
//! folder could hold them, a launcher's tile as the path it opens, and never
//! a file of Hexway's own or inside its folders.

use super::{BundlePart, export_bundle, save_bundle};
use crate::config::config_file::LauncherEntry;
use crate::config::store_from_text;

const STAMP: &str = "2026-10-10T00:00:00Z";

#[test]
fn an_export_takes_only_the_parts_chosen_and_says_what_it_leaves() {
    let store = store_from_text(
        "[hive.h1]\nname = Writing\n[hive_member.h1.m1]\napp = app:Outlook\ntitle = Inbox - lena@corp.example - Outlook\n\
         [routine.r1]\nname = Mail time\n[routine_step.r1.s1]\norder = 1\nkind = hive\ntarget = hive.h1\n\
         [routine.r2]\nname = Fine\n[routine_step.r2.s1]\norder = 1\nkind = open\ntarget = app:x\nmember = hive_member.h1.m1\n\
         [page.p]\norder = 1\n[tile.t]\nparent = page.p\norder = 1\ntarget = routine.r1\n\
         [tile.icon]\nparent = page.p\norder = 2\ntarget = app:y\nicon = image:..\\..\\secret.txt\n",
    );
    let plan = export_bundle(&store, &BundlePart::DEFAULT, &[], None, STAMP);
    assert!(!plan.text.contains("lena@corp.example"), "{}", plan.text);
    assert!(!plan.text.contains("hive"), "{}", plan.text);
    assert!(!plan.text.contains("routine.r1"), "{}", plan.text);
    assert!(plan.text.contains("[routine.r2]"));
    assert_eq!(plan.left_out, ["Mail time"]);
    assert!(plan.images.is_empty(), "{:?}", plan.images);
    assert!(!plan.text.contains("secret"), "{}", plan.text);
    let with_hives = [BundlePart::Commands, BundlePart::Hives];
    let plan = export_bundle(&store, &with_hives, &[], None, STAMP);
    assert!(plan.text.contains("[hive.h1]") && plan.left_out.is_empty());
}

#[test]
fn a_launcher_tile_travels_as_the_path_it_opens() {
    let store = store_from_text(
        "[page.p]\norder = 1\n[tile.t]\nparent = page.p\norder = 1\ntarget = config:launcher.Terminal\n",
    );
    let launchers = [LauncherEntry {
        section_name: "launcher.Terminal".to_owned(),
        label: "Terminal".to_owned(),
        target: "wt.exe".to_owned(),
    }];
    let plan = export_bundle(&store, &BundlePart::DEFAULT, &launchers, None, STAMP);
    assert!(
        plan.text.contains("target = path:wt.exe\nlabel = Terminal"),
        "{}",
        plan.text
    );
    assert!(!plan.text.contains("config:"));
}

#[test]
fn an_export_never_lands_in_hexways_own_folders_or_names() {
    let folder = std::env::temp_dir().join(format!("hexway-bundle-own-{}", std::process::id()));
    let own = folder.join("Hexway");
    let refused = [
        own.join("setup.ini"),
        own.join("images").join("setup.ini"),
        folder.join("config.before-handover-2026-10-09.ini"),
        folder.join("TRUST.INI"),
    ];
    for path in refused {
        assert_eq!(
            save_bundle(&path, "[export]\n", std::slice::from_ref(&own)),
            Err(super::BundleSaveFailed::HexwayOwn),
            "{path:?}"
        );
    }
    let _ = std::fs::remove_dir_all(&folder);
}

#[test]
fn the_review_lists_every_personal_value_the_file_carries() {
    use super::Personal;
    let store = store_from_text(
        "[hive.h1]\nname = Writing\n[hive_member.h1.m1]\napp = app:Outlook\ntitle = Inbox - lena@corp.example\n\
         [routine.r2]\nname = Rebuild\n[routine_step.r2.s1]\norder = 1\nkind = open\ntarget = app:Outlook\ntitle = Draft - notes\n\
         [page.p]\norder = 1\n[tile.u]\nparent = page.p\ntarget = url:file:///C:/Users/Lena/secret.txt\n\
         [command.c]\nkind = run\nname = Edit\nprogram = C:\\Users\\Lena\\bin\\ed.exe\nargument.1 = C:\\Users\\Lena\\notes.txt\n",
    );
    let profile = Some(r"C:\Users\Lena");
    let plan = export_bundle(&store, &BundlePart::DEFAULT, &[], profile, STAMP);
    assert!(
        plan.personal
            .contains(&Personal::Title("Draft - notes".to_owned()))
    );
    assert!(plan.personal.contains(&Personal::FileLink(
        "url:file:///C:/Users/Lena/secret.txt".to_owned()
    )));
    assert!(plan.personal.contains(&Personal::ProfileArgument(
        r"C:\Users\Lena\notes.txt".to_owned()
    )));
    assert!(
        !plan
            .personal
            .iter()
            .any(|value| matches!(value, Personal::Title(title) if title.contains("lena@")))
    );
    let with_hives = [BundlePart::Commands, BundlePart::Hives];
    let plan = export_bundle(&store, &with_hives, &[], profile, STAMP);
    assert!(
        plan.personal
            .contains(&Personal::Title("Inbox - lena@corp.example".to_owned()))
    );
}
