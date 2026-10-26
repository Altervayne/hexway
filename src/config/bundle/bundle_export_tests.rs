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
fn a_member_s_name_travels_with_its_hive_and_a_key_this_build_does_not_know_stays_out() {
    let store = store_from_text(
        "[hive.h1]\nname = Writing\n[hive_member.h1.m1]\nname = Builds\napp = app:Terminal\nmatch_process = wt.exe\n\
         [hive_member.h1.m2]\napp = app:Terminal\nmatch_process = wt.exe\nwing = left\n",
    );
    let plan = export_bundle(&store, &[BundlePart::Hives], &[], None, STAMP);
    assert!(plan.text.contains("name = Builds"), "{}", plan.text);
    assert!(plan.text.contains("[hive_member.h1.m2]"), "the member with a key it does not know still travels");
    let read = store_from_text(&plan.text);
    let members = &read.hives()[0].members;
    assert_eq!(members.iter().map(|member| member.name.clone()).collect::<Vec<_>>(), [Some("Builds".to_owned()), None]);
    assert!(members.iter().all(|member| member.is_usable()), "an unknown key leaves its member read");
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

#[test]
fn icons_for_apps_travel_with_the_look_and_the_persons_own_stays_on_import() {
    let store = store_from_text(
        "[app_icon.a1]\ntarget = app:Pkg!Code\nicon = image:9f3c0a17e2b4d861.png\n\n\
         [app_icon.a2]\ntarget = app:Pkg!Mail\nicon = letters:M\n\n\
         [preset.p1]\nname = Night\nstart_button_icon = image:0123456789abcdef.png\n",
    );
    let plan = export_bundle(&store, &[BundlePart::Look], &[], None, STAMP);
    assert!(plan.text.contains("[app_icon.a1]") && plan.text.contains("[app_icon.a2]"));
    assert!(plan.images.contains(&"9f3c0a17e2b4d861.png".to_owned()));
    assert!(plan.images.contains(&"0123456789abcdef.png".to_owned()));
    let mine = store_from_text("[app_icon.z9]\ntarget = app:pkg!code\nicon = glyph:bolt\n");
    let imported = super::bundle_tests::import(&mine, plan.text.as_bytes(), 0x3000, &[]).expect("an import");
    assert_eq!(imported.app_icons, 1);
    let after = super::bundle_hostile_tests::applied(&mine, &imported);
    let icons = after.start().app_icons();
    assert_eq!(icons.len(), 2);
    assert!(icons.iter().all(|icon| icon.record != "app_icon.a2"));
    assert_eq!(icons[0].record, "app_icon.z9");
}

#[test]
fn no_key_of_any_record_carries_the_profile_folder_but_those_the_review_lists() {
    use super::Personal;
    use crate::config::hives::MEMBER_KEYS;
    use crate::config::start::{APP_ICON_KEYS, MATCH_KEYS, PLACEMENT_KEYS, RUN_KEYS, TILE_KEYS};
    use crate::config::windows::PIN_KEYS;
    const PROFILE: &str = r"C:\Users\Fake";
    let value = |key: &str| match key {
        "target" => format!(r"path:{PROFILE}\x"),
        "app" => format!(r"app:{PROFILE}\x"),
        _ => format!(r"{PROFILE}\x"),
    };
    let record = |header: &str, keys: &[&str]| {
        let lines: String = keys.iter().map(|key| format!("{key} = {}\n", value(key))).collect();
        format!("[{header}]\n{lines}")
    };
    let runs: Vec<&str> = RUN_KEYS.iter().copied().chain(["argument.1"]).collect();
    let mut step: Vec<&str> = MATCH_KEYS.iter().chain(PLACEMENT_KEYS.iter()).copied().collect();
    step.sort_unstable();
    step.dedup();
    let text = [
        "[hive.h]\nname = H\n".to_owned(),
        record("hive_member.h.m", &MEMBER_KEYS),
        record("app_icon.a", &APP_ICON_KEYS),
        record("command.c", &runs),
        record("pin.p", &PIN_KEYS),
        "[page.p]\norder = 1\n".to_owned(),
        record("tile.t", &TILE_KEYS),
        "[routine.r]\nname = R\n".to_owned(),
        record("routine_step.r.s", &step),
        format!("[tile.app]\nparent = page.p\norder = 2\ntarget = app:{PROFILE}\\Apps\\stremio.exe\n"),
        format!("[pin.app]\norder = 2\ntarget = app:{PROFILE}\\Apps\\stremio.exe\n"),
        format!("[app_icon.app]\ntarget = app:{PROFILE}\\Apps\\stremio.exe\nicon = glyph:bolt\n"),
        format!("[command.long]\nkind = run\nname = Long\nprogram = \\\\?\\{PROFILE}\\bin\\x.exe\n"),
    ]
    .join("\n");
    let store = store_from_text(&text);
    let plan = export_bundle(&store, &BundlePart::ALL, &[], Some(PROFILE), STAMP);
    let profile = PROFILE.to_ascii_lowercase();
    let mut kept: Vec<&str> = Vec::new();
    for line in plan.text.lines().filter(|line| line.to_ascii_lowercase().contains(&profile)) {
        let key = line.split_once(" = ").map_or(line, |(key, _)| key);
        assert!(key == "title" || key.starts_with("argument."), "{line}");
        kept.push(key);
    }
    kept.sort_unstable();
    assert_eq!(kept, ["argument.1", "title", "title"], "{}", plan.text);
    let listed = |wanted: &dyn Fn(&Personal) -> bool| plan.personal.iter().filter(|personal| wanted(personal)).count();
    assert_eq!(listed(&|personal| matches!(personal, Personal::Title(_))), 2);
    assert_eq!(listed(&|personal| matches!(personal, Personal::ProfileArgument(_))), 1);
    for written in [
        r"app = app:%USERPROFILE%\x",
        r"program = %USERPROFILE%\x",
        r"label = %USERPROFILE%\x",
        r"target = app:%USERPROFILE%\Apps\stremio.exe",
        r"program = \\?\%USERPROFILE%\bin\x.exe",
    ] {
        assert!(plan.text.contains(written), "{written}: {}", plan.text);
    }
}

#[test]
fn an_export_of_every_part_never_carries_the_account() {
    let store = store_from_text(
        "[account]\nalias = Night shift\npicture = image:9f3c0a17e2b4d861.png\npicture_zoom = 2\n[look]\nform = islands\n",
    );
    let plan = export_bundle(&store, &BundlePart::ALL, &[], None, STAMP);
    assert!(!plan.text.to_ascii_lowercase().contains("account"), "{}", plan.text);
    assert!(!plan.text.contains("Night shift") && !plan.text.contains("9f3c0a17e2b4d861"), "{}", plan.text);
}
