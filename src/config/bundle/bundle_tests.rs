//! Export and import end to end: what a setup file carries and leaves out,
//! and what importing it into someone else's file does and never does.

use super::{
    BundlePart, ImportContext, ImportMode, ImportPlan, ImportRefusal, export_bundle, import_bundle,
};
use crate::config::start::IdSource;
use crate::config::{
    SettingKey, SettingsStore, editor_records, resolve_start_layout, store_from_text,
};

/// Ids from a high counter, so they never meet the fixtures' own.
pub(super) struct Counting(pub(super) u64);

impl IdSource for Counting {
    fn next_value(&mut self) -> u64 {
        self.0 += 1;
        self.0
    }
}

/// Import `bytes` into `store` with ids counted from `start`, avoiding
/// `held`, no shortcut held, pages added.
pub(super) fn import(
    store: &SettingsStore,
    bytes: &[u8],
    start: u64,
    held: &[String],
) -> Result<ImportPlan, ImportRefusal> {
    let context = ImportContext {
        source: &mut Counting(start),
        held_ids: held,
        chords: &[],
        mode: ImportMode::AddPages,
        healed: None,
    };
    import_bundle(store, bytes, context)
}

const SOURCE: &str = "\
[look]
thickness = 40
[colors]
accent = ion
[region]
language = fr
[command.c1]
kind = run
name = Build
program = C:\\Users\\Lena\\bin\\build.exe
[routine.r1]
name = Start work
finish_on = s2
[routine_step.r1.s1]
order = 1
kind = command
target = command.c1
[routine_step.r1.s2]
order = 2
kind = open
target = path:C:\\Users\\Lena\\Dev
screen = screen.aa
zone = left_half
[screen.aa]
device_path = \\\\?\\DISPLAY#SECRET
serial_number = 9999777
position = right
[page.p1]
order = 1
name = Work
[tile.t1]
parent = page.p1
order = 1
target = routine.r1
icon = image:0123456789abcdef.png
icon_mode = fill
migrated_from = launcher.x
";

const TARGET: &str = "\
[look]
bar_style = console
[command.mine]
kind = run
name = Build
program = %USERPROFILE%\\bin\\build.exe
[page.home]
order = 1
[tile.home1]
parent = page.home
order = 1
target = app:Microsoft.Windows.Explorer
";

fn exported() -> String {
    let store = store_from_text(SOURCE);
    let plan = export_bundle(
        &store,
        &BundlePart::DEFAULT,
        &[],
        Some(r"C:\Users\Lena"),
        "2026-10-10T10:00:00Z",
    );
    assert_eq!(plan.images, ["0123456789abcdef.png"]);
    plan.text
}

#[test]
fn a_setup_file_carries_its_parts_portably_and_leaves_the_personal_out() {
    let text = exported();
    assert!(text.contains("[export]\nschema = 1\nparts = look, bar, start, commands, keyboard"));
    assert!(text.contains("thickness = 40") && text.contains("accent = ion"));
    assert!(
        !text.contains("language"),
        "the language is not part of a setup"
    );
    assert!(text.contains(r"program = %USERPROFILE%\bin\build.exe"));
    assert!(text.contains(r"target = path:%USERPROFILE%\Dev"));
    assert!(text.contains("[screen.aa]\nposition = right"));
    assert!(
        !text.contains("SECRET") && !text.contains("9999777"),
        "{text}"
    );
    assert!(!text.contains("migrated_from"));
}

#[test]
fn an_import_adds_fresh_records_after_the_persons_and_matches_their_commands() {
    let target = store_from_text(TARGET);
    let plan = import(&target, exported().as_bytes(), 0x1000, &[]).expect("an import");
    assert_eq!(
        (plan.pages, plan.tiles, plan.routines, plan.commands),
        (1, 1, 1, 0)
    );
    let (after, _) = target
        .with_operations(&plan.operations)
        .expect("it applies");
    let records = editor_records(&after);
    assert_eq!(
        records.commands.len(),
        1,
        "the person's Build is used, not copied"
    );
    let routine = records
        .routines
        .iter()
        .find(|routine| routine.keys.value("name") == Some("Start work"))
        .expect("the routine");
    assert_ne!(routine.keys.id, "r1");
    assert_eq!(routine.steps[0].keys.value("target"), Some("command.mine"));
    assert_eq!(routine.steps[1].keys.value("screen"), Some("right"));
    let finish = routine.keys.value("finish_on").expect("finish_on");
    assert_eq!(finish, routine.steps[1].keys.id);
    let layout = resolve_start_layout(after.start(), &[]);
    assert_eq!(layout.pages.len(), 2, "after the person's page");
    assert_eq!(
        after.setting_text(SettingKey::Thickness).as_deref(),
        Some("40")
    );
    assert_eq!(
        after.setting_text(SettingKey::BarStyle),
        None,
        "the setup's look replaces the person's, keys it leaves out included"
    );
    assert!(
        after
            .start()
            .routines()
            .iter()
            .all(|routine| routine.usable)
    );
    let lines = after.line_texts().join("\n");
    assert!(!lines.contains("image:"), "pictures stay behind");
}

#[test]
fn an_import_never_draws_an_id_trust_has_held() {
    let target = store_from_text(TARGET);
    let held = vec!["00001001".to_owned(), "00001002".to_owned()];
    let plan = import(&target, exported().as_bytes(), 0x1000, &held).expect("an import");
    let text: Vec<String> = plan
        .operations
        .iter()
        .map(|operation| format!("{operation:?}"))
        .collect();
    assert!(
        text.iter()
            .all(|line| !line.contains("00001001") && !line.contains("00001002"))
    );
}

#[test]
fn a_reference_the_file_does_not_hold_takes_what_holds_it_out() {
    let text = format!(
        "{}\n[tile.lost]\nparent = page.p1\norder = 2\ntarget = routine.nowhere\n\n[tile.orphan]\nparent = page.gone\norder = 1\ntarget = app:x\n",
        exported()
    );
    let plan = import(&store_from_text(TARGET), text.as_bytes(), 9, &[]).expect("an import");
    assert_eq!(plan.tiles, 1);
    assert!(plan.left_out_count() >= 2);
}

#[test]
fn a_file_that_is_not_a_setup_or_is_newer_is_refused() {
    let target: SettingsStore = store_from_text(TARGET);
    let refused = |text: &str| import(&target, text.as_bytes(), 0, &[]).err();
    assert_eq!(
        refused("[look]\nthickness = 40\n"),
        Some(ImportRefusal::NotASetup)
    );
    assert_eq!(
        refused("[export]\nschema = 2\nparts = look\n[look]\nthickness = 40\n"),
        Some(ImportRefusal::NewerSchema)
    );
    assert_eq!(
        import(&target, &[0xff, 0xfe, 0x00], 0, &[]).err(),
        Some(ImportRefusal::Unreadable)
    );
}

#[test]
fn a_preset_comes_in_with_a_fresh_id_and_the_look_chooses_it_there() {
    let text = "[export]\nschema = 1\nparts = look\n\n[look]\npreset = preset.0a1b2c3d\n\n\
                [preset.0a1b2c3d]\nname = Night desk\nbase = dock\nthickness = 40\n\
                start_button_icon = image:fedcba9876543210.png\n";
    let target = store_from_text("[preset.0a1b2c3d]\nname = Mine\n");
    let plan = import(&target, text.as_bytes(), 0x2000, &[]).expect("an import");
    assert_eq!(plan.presets, 1);
    let after = super::bundle_hostile_tests::applied(&target, &plan);
    let presets = &after.look().user_presets;
    assert_eq!(presets.len(), 2);
    let imported = presets.iter().find(|preset| preset.id != "0a1b2c3d").expect("a fresh one");
    assert_eq!(imported.name.as_deref(), Some("Night desk"));
    assert_eq!(after.look().user_preset.as_deref(), Some(imported.id.as_str()));
    // The picture is not in the file, so the preset keeps the logo.
    assert_eq!(imported.look.start_button.icon, None);
    assert_eq!(plan.left_out_count(), 1);
    let dangling = "[export]\nschema = 1\nparts = look\n\n[look]\npreset = preset.0f0f0f0f\nthickness = 32\n";
    let plan = import(&target, dangling.as_bytes(), 0x2000, &[]).expect("an import");
    assert!(
        plan.operations.iter().all(|operation| !format!("{operation:?}").contains("0f0f0f0f")),
        "{:?}",
        plan.operations
    );
}
