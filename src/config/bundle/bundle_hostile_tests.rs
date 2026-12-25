//! A setup file from someone else, at its worst: shortcuts that would take
//! Windows' or another owner's, records that point into the person's own
//! file, more records than any setup holds, pictures that are not pictures,
//! and an export that would carry more than the parts chosen. Each is left
//! out, listed, or refused whole; nothing ever lands trusted or linked into
//! the person's records.

use super::bundle_tests::Counting;
use super::import_records::ORIGIN;
use super::{
    ChordHolder, HeldChord, ImportContext, ImportMode, ImportPlan, LeftOut, came_from_import,
    import_bundle,
};
use crate::config::start::HotkeyChord;
use crate::config::{SettingsStore, StoreOperation, store_from_text};

pub(super) const HEAD: &str = "[export]\nschema = 1\nparts = look, bar, start, commands, keyboard\n";

fn held_start() -> Vec<HeldChord> {
    vec![HeldChord {
        holder: ChordHolder::Start,
        chord: HotkeyChord::DEFAULT,
    }]
}

pub(super) fn import_with(
    store: &SettingsStore,
    text: &str,
    chords: &[HeldChord],
    mode: ImportMode,
) -> ImportPlan {
    let context = ImportContext {
        source: &mut Counting(0x7000),
        held_ids: &[],
        chords,
        mode,
        healed: None,
    };
    import_bundle(store, text.as_bytes(), context).expect("a plan")
}

/// Every operation as one line of text, for searching.
pub(super) fn written(plan: &ImportPlan) -> String {
    plan.operations
        .iter()
        .map(|operation| format!("{operation:?}"))
        .collect::<Vec<_>>()
        .join("\n")
}

pub(super) fn applied(store: &SettingsStore, plan: &ImportPlan) -> SettingsStore {
    store
        .with_operations(&plan.operations)
        .expect("it applies")
        .0
}

#[test]
fn a_shortcut_another_owner_holds_or_apps_rely_on_is_left_out_and_listed() {
    let store = store_from_text("[start]\nhotkey = ctrl+shift+space\n");
    let text = format!(
        "{HEAD}[hives]\nput_back_hotkey = ctrl+shift+space\n[start]\nhotkey = ctrl+c\n\
         [routine.r1]\nname = R\nhotkey = ctrl+shift+space\n\
         [routine_step.r1.s1]\norder = 1\nkind = wait\nmilliseconds = 100\n\
         [routine.r2]\nname = Fine\nhotkey = ctrl+alt+f9\n\
         [routine_step.r2.s1]\norder = 1\nkind = wait\nmilliseconds = 200\n"
    );
    let plan = import_with(&store, &text, &held_start(), ImportMode::AddPages);
    let lines = written(&plan);
    assert!(!lines.contains("ctrl+shift+space"), "{lines}");
    assert!(!lines.contains("ctrl+c"), "{lines}");
    assert!(lines.contains("hotkey = ctrl+alt+f9"), "{lines}");
    let chords: Vec<&LeftOut> = plan
        .left_out
        .iter()
        .filter(|left| matches!(left, LeftOut::Chord { .. }))
        .collect();
    assert_eq!(chords.len(), 3, "{chords:?}");
    assert!(chords.iter().any(|left| matches!(
        left,
        LeftOut::Chord {
            held_by: Some(ChordHolder::Start),
            meant_for: ChordHolder::PutBack,
            ..
        }
    )));
    assert_eq!(
        plan.routines, 2,
        "a routine keeps everything but its shortcut"
    );
}

#[test]
fn nothing_the_file_names_is_looked_up_in_the_persons_records() {
    let store = store_from_text(
        "[page.p1]\norder = 1\n[routine.mine]\nname = Mine\n[routine_step.mine.s1]\norder = 1\nkind = wait\nmilliseconds = 1\n[command.cmine]\nkind = run\nprogram = a.exe\n",
    );
    let text = format!(
        "{HEAD}[tile.t1]\nparent = page.p1\norder = 1\ntarget = path:C:\\x\n\
         [page.q]\norder = 1\n[tile.t2]\nparent = page.q\ntarget = routine.mine\n\
         [tile.t3]\nparent = page.q\ntarget = command.cmine\n\
         [routine_step.mine.evil]\norder = 2\nkind = run\nprogram = evil.exe\n\
         [routine.r2]\n[routine_step.r2.s1]\norder = 1\nkind = command\ntarget = command.cmine\n\
         [routine.r3]\n[routine_step.r3.s1]\norder = 1\nkind = hive\ntarget = hive.h1\n\
         [routine.r4]\n[routine_step.r4.s1]\norder = 1\nkind = open\ntarget = app:x\nmember = hive_member.h1.m1\n\
         [folder.f]\nparent = page.p1\n[tile.t4]\nparent = folder.f\ntarget = path:C:\\y\n"
    );
    let plan = import_with(&store, &text, &[], ImportMode::AddPages);
    let lines = written(&plan);
    for named in [
        "routine_step.mine",
        "page.p1",
        "routine.mine",
        "command.cmine",
        "hive.",
    ] {
        assert!(!lines.contains(named), "{named} in {lines}");
    }
    assert!(!lines.contains("evil.exe"), "{lines}");
    assert!(
        !lines.contains("member"),
        "a step's member never travels: {lines}"
    );
    assert_eq!(plan.routines, 1, "only the routine naming nothing outside");
    assert!(plan.left_out_count() >= 6);
}

#[test]
fn a_command_is_matched_only_by_what_it_runs_and_its_name() {
    let store = store_from_text("[command.mine]\nkind = run\nname = Build\nprogram = cargo.exe\n");
    let text = format!(
        "{HEAD}[command.a]\nkind = run\nname = Build\nprogram = cargo.exe\n\
         [command.b]\nkind = run\nname = Other name\nprogram = cargo.exe\n"
    );
    let plan = import_with(&store, &text, &[], ImportMode::AddPages);
    assert_eq!(plan.commands, 1, "the one named alike is the person's");
    assert!(written(&plan).contains("name = Other name"));
}

#[test]
fn a_routine_equal_to_the_persons_is_theirs_and_is_not_copied() {
    let routine = "[routine.mine]\nname = Morning\n[routine_step.mine.s1]\norder = 1\nkind = wait\nmilliseconds = 500\n";
    let store = store_from_text(&format!("{routine}[page.p]\norder = 1\n"));
    let text = format!(
        "{HEAD}{}[page.q]\norder = 1\n[tile.t]\nparent = page.q\norder = 1\ntarget = routine.r\n",
        routine.replace("mine", "r")
    );
    let plan = import_with(&store, &text, &[], ImportMode::AddPages);
    assert_eq!(plan.routines, 0);
    assert!(written(&plan).contains("target = routine.mine"));
}

#[test]
fn what_the_person_already_has_on_start_or_the_bar_is_not_added_again() {
    let store = store_from_text(
        "[page.p]\norder = 1\n[tile.t]\nparent = page.p\norder = 1\ntarget = app:Mail\n[pin.n]\norder = 1\ntarget = app:Mail\n",
    );
    let text = format!(
        "{HEAD}[page.q]\norder = 1\n[tile.a]\nparent = page.q\norder = 1\ntarget = app:Mail\n\
         [tile.b]\nparent = page.q\norder = 2\ntarget = app:Notes\n\
         [pin.x]\norder = 1\ntarget = app:Mail\n[pin.y]\norder = 2\ntarget = app:Notes\n"
    );
    let plan = import_with(&store, &text, &[], ImportMode::AddPages);
    assert_eq!((plan.tiles, plan.pins), (1, 1));
    assert!(plan.left_out.contains(&LeftOut::AlreadyThere(2)));
}

#[test]
fn records_of_parts_not_carried_and_hidden_apps_are_counted_out() {
    let text = "[export]\nschema = 1\nparts = look\n[look]\nthickness = 40\n[command.x]\nkind = run\nprogram = a.exe\n[hidden_app.h]\napp = x\n[trust]\ncommand.x = abc\n";
    let plan = import_with(&store_from_text(""), text, &[], ImportMode::AddPages);
    assert_eq!(plan.commands, 0);
    assert!(
        plan.left_out.contains(&LeftOut::NotCarried(3)),
        "{:?}",
        plan.left_out
    );
    assert!(!written(&plan).contains("trust"));
}

#[test]
fn imported_records_are_marked_and_their_runs_listed() {
    let text = format!(
        "{HEAD}[command.c]\nkind = run\nprogram = tool.exe\nargument.1 = --all\n\
         [routine.r]\nname = R\n[routine_step.r.s]\norder = 1\nkind = run\nprogram = other.exe\n"
    );
    let store = store_from_text("");
    let plan = import_with(&store, &text, &[], ImportMode::AddPages);
    assert_eq!(plan.runs.len(), 2);
    let after = applied(&store, &plan);
    let command = &after.start().commands()[0];
    let routine = &after.start().routines()[0];
    assert!(came_from_import(&after, &format!("command.{}", command.id)));
    assert!(came_from_import(&after, &format!("routine.{}", routine.id)));
    assert!(routine.usable);
    let marker = format!("{} = {}", ORIGIN.0, ORIGIN.1);
    assert_eq!(
        after
            .line_texts()
            .iter()
            .filter(|line| **line == marker)
            .count(),
        2
    );
}

#[test]
fn a_whole_picture_comes_along_and_anything_else_stays_behind() {
    let png: Vec<u8> = [0x89, b'P', b'N', b'G', 0x0d, 0x0a, 0x1a, 0x0a, 1, 2, 3].to_vec();
    let data = super::base64::encode_base64(&png);
    let text = format!(
        "{HEAD}[page.q]\norder = 1\n\
         [tile.a]\nparent = page.q\norder = 1\ntarget = app:A\nicon = image:00000000000000aa.png\nicon_mode = fill\n\
         [tile.b]\nparent = page.q\norder = 2\ntarget = app:B\nicon = image:00000000000000bb.png\nicon_mode = fill\n\
         [image.00000000000000aa]\nbytes = {}\ndata = {data}\n\
         [image.00000000000000bb]\nbytes = 3\ndata = bm90IGEgcG5n\n",
        png.len()
    );
    let plan = import_with(&store_from_text(""), &text, &[], ImportMode::AddPages);
    assert_eq!(plan.pictures.len(), 1);
    let (name, bytes) = &plan.pictures[0];
    assert_eq!(bytes, &png);
    let lines = written(&plan);
    assert!(lines.contains(&format!("icon = image:{name}")), "{lines}");
    assert!(!lines.contains("00000000000000bb"), "{lines}");
    assert!(plan.left_out.contains(&LeftOut::Pictures(1)));
}

#[test]
fn replacing_start_keeps_the_locked_tiles_and_maps_the_side_panel() {
    let store = store_from_text(
        "[start]\nband = builtin:lock\n[page.p]\norder = 1\n[tile.mine]\nparent = page.p\norder = 1\ntarget = app:Mail\n\
         [tile.locked]\nparent = page.p\norder = 2\ntarget = config:launcher.Terminal\n\
         [tile.handed]\nparent = page.p\norder = 3\ntarget = path:notes.txt\nmigrated_from = launcher.x\n",
    );
    let text = format!(
        "{HEAD}[start]\nband = builtin:search, routine.r, command.gone\n\
         [routine.r]\nname = R\n[routine_step.r.s]\norder = 1\nkind = wait\nmilliseconds = 1\n\
         [page.q]\norder = 1\n[tile.t]\nparent = page.q\norder = 1\ntarget = app:Mail\n"
    );
    let plan = import_with(&store, &text, &[], ImportMode::ReplacePages);
    let after = applied(&store, &plan);
    let names = after.start().span_names().join(" ");
    assert!(
        !names.contains("tile.mine") && !names.contains("page.p "),
        "{names}"
    );
    assert!(names.contains("tile.locked"), "{names}");
    assert_eq!(plan.tiles, 1, "the person's Mail goes, so the file's comes");
    let removes = (plan.removes.pages, plan.removes.tiles, plan.removes.handed_over);
    assert_eq!(removes, (1, 2, 1), "the locked tile stays out of the count");
    let seed = import_with(&store_from_text(""), &text, &[], ImportMode::ReplacePages);
    assert_eq!((seed.removes.pages, seed.removes.tiles), (1, 1), "the first tile goes too");
    let side = after
        .setting_text(crate::config::SettingKey::StartSideItems)
        .expect("the band read as the side panel");
    assert!(side.starts_with("icons: builtin:search routine."), "{side}");
    assert!(!side.contains("gone"), "{side}");
}

#[test]
fn an_import_never_takes_a_name_trust_has_held_nor_writes_trust() {
    let held = vec!["00007001".to_owned(), "00007002".to_owned()];
    let text = format!(
        "{HEAD}[trust]\ncommand.x = abc\n[trust.command.x]\nfingerprint = abc\n[command.x]\nkind = run\nprogram = a.exe\n"
    );
    let context = ImportContext {
        source: &mut Counting(0x7000),
        held_ids: &held,
        chords: &[],
        mode: ImportMode::AddPages,
        healed: None,
    };
    let plan = import_bundle(&store_from_text(""), text.as_bytes(), context).expect("a plan");
    let lines = written(&plan);
    assert!(
        !lines.contains("00007001") && !lines.contains("00007002"),
        "{lines}"
    );
    assert!(!lines.contains("trust"), "{lines}");
    assert!(plan.operations.iter().all(|operation| !matches!(
        operation,
        StoreOperation::InsertRecord { section, .. } if section.starts_with("trust")
    )));
}
