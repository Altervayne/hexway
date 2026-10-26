//! The handover's invariants: what `config.ini` sets moves into
//! `settings.ini` as written, the launchers' tiles become ordinary tiles
//! where they showed, the result resolves the same without `config.ini`, and
//! a file that sets a screen's own bar, or nothing, is not handed over.

use super::{HandoverRefusal, plan_handover, same_settings, same_start};
use crate::config::start::IdSource;
use crate::config::{
    ConfigFile, ScreenFacts, SettingsStore, editor_records, reload_config_file, resolve,
    resolve_start_layout, store_from_text,
};

struct Counting(u64);

impl IdSource for Counting {
    fn next_value(&mut self) -> u64 {
        self.0 += 1;
        self.0
    }
}

const SCREENS: [ScreenFacts<'static>; 1] = [ScreenFacts {
    device_name: r"\\.\DISPLAY1",
    is_main: true,
    is_primary: true,
    bar: None,
}];

fn settings(store: &SettingsStore, config_file: &ConfigFile) -> crate::config::EffectiveSettings {
    resolve(store.look(), config_file, &SCREENS, crate::config::ThemeRules::UNCHECKED).settings
}

fn config(text: &str) -> ConfigFile {
    reload_config_file(Some(text.as_bytes())).expect("the file reads")
}

#[test]
fn a_handed_over_setup_resolves_and_shows_the_same_without_config_ini() {
    let config_file = config(
        "[look]\nthickness = 40\nbar_style = console\n[launcher.Terminal]\nlabel = Terminal\ntarget = wt.exe\n",
    );
    let store = store_from_text("");
    let before = settings(&store, &config_file);
    let locks = before.locks().to_vec();
    let handover =
        plan_handover(&store, &config_file, &locks, &mut Counting(0), &[]).expect("a handover");
    assert_eq!(handover.keys, 2);
    assert_eq!(handover.tiles.len(), 1);
    let (after, _) = store
        .with_operations(&handover.operations)
        .expect("it applies");
    let none = ConfigFile::default();
    assert!(same_settings(&before, &settings(&after, &none)));
    let launchers = &config_file.launcher.entries;
    let shown_before = resolve_start_layout(store.start(), launchers);
    let shown_after = resolve_start_layout(after.start(), &[]);
    assert!(same_start(&shown_before, launchers, &shown_after));
    assert_eq!(
        after
            .setting_text(crate::config::SettingKey::Thickness)
            .as_deref(),
        Some("40")
    );
    let lines = after.line_texts().join("\n");
    assert!(lines.contains("target = path:wt.exe"), "{lines}");
    assert!(
        lines.contains("migrated_from = launcher.terminal"),
        "{lines}"
    );
    assert!(editor_records(&after).commands.is_empty());
}

#[test]
fn a_handover_over_a_key_s_older_name_takes_the_older_name_out() {
    let config_file = config("[media]\nplace_centered = left\n");
    let store = store_from_text("[media]\nplace_centred = end\n");
    let before = settings(&store, &config_file);
    let locks = before.locks().to_vec();
    let handover = plan_handover(&store, &config_file, &locks, &mut Counting(0), &[]).expect("a handover");
    assert_eq!(handover.keys, 1);
    let (after, _) = store.with_operations(&handover.operations).expect("it applies");
    let lines = after.line_texts();
    assert!(lines.iter().any(|line| line == "place_centered = left"), "{lines:?}");
    assert!(!lines.iter().any(|line| line.starts_with("place_centred")), "{lines:?}");
    assert!(same_settings(&before, &settings(&after, &ConfigFile::default())), "the locked choice holds");
}

#[test]
fn a_file_with_a_screen_of_its_own_or_with_nothing_is_not_handed_over() {
    let store = store_from_text("");
    let screens = config("[\\\\.\\DISPLAY1]\nedge = top\n");
    assert_eq!(
        plan_handover(&store, &screens, &[], &mut Counting(0), &[]),
        Err(HandoverRefusal::ScreenSections)
    );
    let empty = config("; nothing here\n");
    assert_eq!(
        plan_handover(&store, &empty, &[], &mut Counting(0), &[]),
        Err(HandoverRefusal::NothingToHand)
    );
}

#[test]
fn a_changed_result_is_told_apart() {
    let config_file = config("[look]\nthickness = 40\n");
    let store = store_from_text("");
    let before = settings(&store, &config_file);
    let other = store_from_text("[look]\nthickness = 32\n");
    assert!(!same_settings(
        &before,
        &settings(&other, &ConfigFile::default())
    ));
}

#[test]
fn a_look_or_a_tile_size_that_changes_is_told_apart() {
    let config_file = config("[look]\nbar_style = console\n");
    let store = store_from_text("");
    let before = settings(&store, &config_file);
    let premium = store_from_text("[look]\nbar_style = premium\n");
    assert!(!same_settings(
        &before,
        &settings(&premium, &ConfigFile::default())
    ));
    let small = store_from_text(
        "[page.p]\norder = 1\n[tile.t]\nparent = page.p\norder = 1\ntarget = app:x\n",
    );
    let wide = store_from_text(
        "[page.p]\norder = 1\n[tile.t]\nparent = page.p\norder = 1\ntarget = app:x\nsize = wide\n",
    );
    let shown = |store: &SettingsStore| resolve_start_layout(store.start(), &[]);
    assert!(same_start(&shown(&small), &[], &shown(&small)));
    assert!(!same_start(&shown(&small), &[], &shown(&wide)));
}

#[test]
fn a_locked_tile_left_as_it_was_does_not_look_the_same_without_config_ini() {
    let config_file = config("[launcher.Terminal]\nlabel = Terminal\ntarget = wt.exe\n");
    let store = store_from_text(
        "[page.p]\norder = 1\n[tile.t]\nparent = page.p\norder = 1\ntarget = config:launcher.Terminal\n",
    );
    let launchers = &config_file.launcher.entries;
    let before = resolve_start_layout(store.start(), launchers);
    let unconverted = resolve_start_layout(store.start(), &[]);
    assert!(!same_start(&before, launchers, &unconverted));
}

#[test]
fn a_launcher_with_no_label_of_its_own_gets_none_written() {
    let config_file = config("[launcher]\ntarget = wt.exe\n");
    let store = store_from_text("");
    let locks = settings(&store, &config_file).locks().to_vec();
    let handover = plan_handover(&store, &config_file, &locks, &mut Counting(0), &[]).expect("one");
    let (after, _) = store
        .with_operations(&handover.operations)
        .expect("it applies");
    let lines = after.line_texts().join("\n");
    assert!(lines.contains("target = path:wt.exe"), "{lines}");
    assert!(!lines.contains("label ="), "{lines}");
}

#[test]
fn a_handover_run_again_after_a_lost_rename_copies_nothing_twice() {
    let config_file = config("[launcher.Terminal]\nlabel = Terminal\ntarget = wt.exe\n");
    let store = store_from_text("");
    let locks = settings(&store, &config_file).locks().to_vec();
    let first = plan_handover(&store, &config_file, &locks, &mut Counting(0), &[]).expect("first");
    let (crashed, _) = store
        .with_operations(&first.operations)
        .expect("it applies");
    let second =
        plan_handover(&crashed, &config_file, &locks, &mut Counting(100), &[]).expect("second");
    assert_eq!(second.already, ["launcher.terminal"]);
    assert!(second.tiles.is_empty());
    let (after, _) = crashed
        .with_operations(&second.operations)
        .expect("it applies");
    let lines = after.line_texts().join("\n");
    assert_eq!(lines.matches("target = path:wt.exe").count(), 1, "{lines}");
    let launchers = &config_file.launcher.entries;
    let left: Vec<_> = launchers
        .iter()
        .filter(|launcher| {
            !second
                .already
                .contains(&launcher.section_name.to_ascii_lowercase())
        })
        .cloned()
        .collect();
    let before = resolve_start_layout(crashed.start(), launchers);
    assert!(same_start(
        &before,
        &left,
        &resolve_start_layout(after.start(), &[])
    ));
}

#[test]
fn undoing_a_handover_on_first_tiles_gives_back_exactly_what_was_there() {
    use crate::config::{Step, StepDirection, plan_step};
    let config_file = config("[launcher.Terminal]\nlabel = Terminal\ntarget = wt.exe\n");
    let store = store_from_text("");
    let locks = settings(&store, &config_file).locks().to_vec();
    let handover = plan_handover(&store, &config_file, &locks, &mut Counting(0), &[]).expect("one");
    let (after, changes) = store
        .with_operations(&handover.operations)
        .expect("it applies");
    assert!(!after.start().shows_seed());
    let step = Step {
        label: String::new(),
        changes,
    };
    let undo = plan_step(&step, &after, StepDirection::Undo);
    assert_eq!(undo.skipped, 0, "{:?}", undo.operations);
    let (back, _) = after.with_operations(&undo.operations).expect("it applies");
    assert!(
        back.start().shows_seed(),
        "{}",
        back.line_texts().join("\n")
    );
    assert!(back.start().span_names().is_empty());
    let launchers = &config_file.launcher.entries;
    assert_eq!(
        resolve_start_layout(back.start(), launchers),
        resolve_start_layout(store.start(), launchers)
    );
}

#[test]
fn the_locked_tile_of_a_launcher_handed_over_before_goes() {
    let config_file = config("[launcher.Terminal]\nlabel = Terminal\ntarget = wt.exe\n");
    let store = store_from_text(
        "[page.p]\norder = 1\n[tile.copy]\nparent = page.p\norder = 1\ntarget = path:wt.exe\nmigrated_from = launcher.terminal\n[tile.locked]\nparent = page.p\norder = 2\ntarget = config:launcher.Terminal\n",
    );
    let handover = plan_handover(&store, &config_file, &[], &mut Counting(0), &[]).expect("one");
    let (after, _) = store
        .with_operations(&handover.operations)
        .expect("it applies");
    let names = after.start().span_names().join(" ");
    assert!(
        names.contains("tile.copy") && !names.contains("tile.locked"),
        "{names}"
    );
}
