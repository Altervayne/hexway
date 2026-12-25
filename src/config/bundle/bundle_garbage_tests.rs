//! A setup file that is wrong in small ways: keys no class knows, records
//! parented or aimed where they cannot go, pictures whose bytes do not add
//! up, a file whose only content is a refused shortcut, and more sections
//! than any setup holds. Each is left out and counted, or refused whole.

use super::base64::encode_base64;
use super::bundle_tests::Counting;
use super::{
    ImportContext, ImportMode, ImportPlan, ImportRefusal, LeftOut, PICTURE_CAP, RECORD_LIMITS,
    SECTION_LIMIT, import_bundle,
};
use crate::config::{SettingsStore, store_from_text};

const HEAD: &str = "[export]\nschema = 1\nparts = look, bar, start, commands, keyboard\n";
const SIGNATURE: [u8; 8] = [0x89, b'P', b'N', b'G', 0x0d, 0x0a, 0x1a, 0x0a];

fn planned(store: &SettingsStore, body: &str) -> Result<ImportPlan, ImportRefusal> {
    let context = ImportContext {
        source: &mut Counting(0x7000),
        held_ids: &[],
        chords: &[],
        mode: ImportMode::AddPages,
        healed: None,
    };
    import_bundle(store, format!("{HEAD}{body}").as_bytes(), context)
}

fn written(plan: &ImportPlan) -> String {
    plan.operations
        .iter()
        .map(|operation| format!("{operation:?}"))
        .collect::<Vec<_>>()
        .join("\n")
}

/// A tile on a page of its own, showing the picture named `name` as `bytes`
/// declares and `data` holds.
fn picture(name: &str, bytes: usize, data: &str) -> String {
    format!(
        "[page.p]\norder = 1\n[tile.t]\nparent = page.p\norder = 1\ntarget = app:A\nicon = image:{name}.png\n\
         [image.{name}]\nbytes = {bytes}\ndata = {data}\n"
    )
}

#[test]
fn keys_no_class_knows_are_left_out_and_counted() {
    let body = "[command.c]\nkind = run\nprogram = a.exe\ntrusted = yes\nfingerprint = abc\norigin = hand\n";
    let plan = planned(&store_from_text(""), body).expect("a plan");
    let lines = written(&plan);
    assert!(
        !lines.contains("trusted") && !lines.contains("fingerprint"),
        "{lines}"
    );
    assert!(!lines.contains("origin = hand"), "{lines}");
    assert!(
        plan.left_out.contains(&LeftOut::NotCarried(2)),
        "{:?}",
        plan.left_out
    );
}

#[test]
fn records_parented_or_aimed_where_they_cannot_go_are_left_out() {
    let body = "[page.p]\norder = 1\n[command.c]\nkind = run\nprogram = a.exe\n\
        [tile.under_command]\nparent = command.c\ntarget = path:C:\\b\n\
        [tile.hive]\nparent = page.p\ntarget = hive.h\n\
        [tile.launcher]\nparent = page.p\ntarget = config:launcher.x\n\
        [folder.f]\nparent = page.p\n[folder.nested]\nparent = folder.f\n\
        [pin.link]\norder = 1\ntarget = url:file:///C:/Windows/System32/cmd.exe\n\
        [tile.fine]\nparent = page.p\ntarget = app:Notes\n";
    let plan = planned(&store_from_text(""), body).expect("a plan");
    let lines = written(&plan);
    assert!(!lines.contains("parent = command."), "{lines}");
    assert!(!lines.contains("hive.h") && !lines.contains("config:") && !lines.contains("cmd.exe"));
    assert_eq!((plan.tiles, plan.pins), (1, 0), "{lines}");
    assert!(
        plan.left_out.contains(&LeftOut::Unresolved(5)),
        "{:?}",
        plan.left_out
    );
}

#[test]
fn a_routine_naming_a_hive_stays_out_even_when_the_file_holds_the_hive() {
    let body = "[hive.h1]\nname = Writing\n[routine.r]\nname = R\n\
        [routine_step.r.s]\norder = 1\nkind = hive\ntarget = hive.h1\n";
    let plan = planned(&store_from_text(""), body).expect("a plan");
    assert_eq!(plan.routines, 0);
    assert!(!written(&plan).contains("hive."));
}

#[test]
fn a_picture_is_taken_only_whole_as_declared_and_a_png() {
    let mut png = SIGNATURE.to_vec();
    png.extend_from_slice(b"rest");
    let data = encode_base64(&png);
    let store = store_from_text("");
    let whole = planned(&store, &picture("aa", png.len(), &data)).expect("a plan");
    assert_eq!(whole.pictures.len(), 1);
    let miscounted = planned(&store, &picture("aa", 999, &data)).expect("a plan");
    assert!(miscounted.pictures.is_empty());
    let text = encode_base64(b"not a picture at all");
    let not_png = planned(&store, &picture("aa", 20, &text)).expect("a plan");
    assert!(not_png.pictures.is_empty());
    assert!(not_png.left_out.contains(&LeftOut::Pictures(1)));
}

#[test]
fn a_picture_past_the_cap_is_never_decoded_into_the_plan() {
    let mut big = SIGNATURE.to_vec();
    big.resize(PICTURE_CAP, 0);
    let data = encode_base64(&big);
    let plan = planned(&store_from_text(""), &picture("bb", big.len(), &data)).expect("a plan");
    assert!(plan.pictures.is_empty());
}

#[test]
fn a_file_whose_only_shortcut_is_refused_says_why_rather_than_empty() {
    let plan = planned(&store_from_text(""), "[start]\nhotkey = ctrl+c\n").expect("a plan");
    assert!(plan.operations.is_empty());
    assert!(matches!(plan.left_out.as_slice(), [LeftOut::Chord { .. }]));
}

#[test]
fn more_sections_than_any_setup_holds_is_refused() {
    let body: String = (0..=SECTION_LIMIT)
        .map(|index| format!("[x{index}]\nk = v\n"))
        .collect();
    assert_eq!(
        planned(&store_from_text(""), &body).err(),
        Some(ImportRefusal::TooMany(RECORD_LIMITS.len(), SECTION_LIMIT))
    );
}

#[test]
fn an_account_in_a_setup_file_is_left_out_and_never_removed() {
    let mine = store_from_text("[account]\nalias = Mine\npicture = glyph:bolt\n[look]\nform = islands\n");
    let body = "[look]\nform = docked\n[account]\nalias = Theirs\npicture = glyph:lock\npicture_zoom = 2\n";
    let plan = planned(&mine, body).expect("a plan");
    let lines = written(&plan);
    assert!(!lines.to_ascii_lowercase().contains("account"), "{lines}");
    assert!(!lines.contains("Theirs"), "{lines}");
    assert!(plan.left_out.contains(&LeftOut::NotCarried(3)), "{:?}", plan.left_out);
    let without = planned(&mine, "[look]\nform = docked\n").expect("a plan");
    assert!(!written(&without).to_ascii_lowercase().contains("account"));
}
