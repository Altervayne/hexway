//! The tests of the Start read side: records read from `settings.ini` text,
//! what they report, and the layout they resolve to with the `config.ini`
//! launchers and the seed. Nothing here writes a file.

use super::{DefaultName, StartItem, StartLayout, TileSize, TileTarget, resolve_start_layout, test_folder_name};
use crate::config::config_file::LauncherEntry;
use crate::config::diagnostic::{Diagnostic, DiagnosticKind, FilePolicy, report_lines};
use crate::config::settings::SettingsStore;

/// Read `text` as `settings.ini`, returning the store and its report lines.
fn read(text: &str) -> (SettingsStore, Vec<String>) {
    let mut diagnostics: Vec<Diagnostic> = Vec::new();
    let store =
        SettingsStore::from_bytes(Some(text.as_bytes()), &mut diagnostics).expect("decodes");
    let lines = report_lines(
        "settings.ini",
        FilePolicy::SettingsFile,
        diagnostics.clone(),
    );
    (store, lines)
}

fn launcher(section: &str, label: &str, target: &str) -> LauncherEntry {
    LauncherEntry {
        section_name: section.to_owned(),
        label: label.to_owned(),
        target: target.to_owned(),
    }
}

fn labels(layout: &StartLayout, page: usize) -> Vec<String> {
    layout.pages[page]
        .items
        .iter()
        .map(|item| match item {
            StartItem::Tile(tile) => tile.test_name(),
            StartItem::Folder { name, .. } => format!("[{}]", test_folder_name(name)),
            StartItem::Label(label) => format!("label {}", label.text),
            StartItem::Panel(panel) => format!("panel {}", panel.record),
        })
        .collect()
}

#[test]
fn a_file_with_no_layout_shows_the_seed_then_the_unnamed_launchers() {
    let (store, _) = read("[look]\nform = docked\n");
    let launchers = [launcher("launcher.Notepad", "Notepad", "notepad.exe")];
    let layout = resolve_start_layout(store.start(), &launchers);
    assert_eq!(layout.pages.len(), 1);
    assert_eq!(
        labels(&layout, 0),
        ["Files", "Settings", "Hexway settings", "Notepad"]
    );
    let StartItem::Tile(notepad) = &layout.pages[0].items[3] else {
        panic!("a tile");
    };
    assert!(notepad.locked);
    assert_eq!(
        notepad.target,
        Some(TileTarget::Launcher("launcher.notepad".to_owned()))
    );
}

#[test]
fn a_pinned_file_explorer_names_its_app_never_the_seed_word() {
    let text = "[page.a]\norder = 1\n\
                [tile.e]\nparent = page.a\ntarget = app:Microsoft.Windows.Explorer\n";
    let (store, lines) = read(text);
    assert!(lines.is_empty(), "{lines:?}");
    let layout = resolve_start_layout(store.start(), &[]);
    let StartItem::Tile(tile) = &layout.pages[0].items[0] else {
        panic!("a tile");
    };
    assert_eq!(tile.label, "Explorer");
    assert!(tile.label_from_app, "Start names it by the installed app");
    assert_eq!(tile.default_name, None);
}

#[test]
fn order_then_file_position_places_tiles_and_folders() {
    let text = "[page.b]\norder = 2\nname = Play\n[page.a]\norder = 1\n\
                [tile.three]\nparent = page.a\ntarget = url:https://example.com\n\
                [tile.one]\nparent = page.a\norder = 1\ntarget = path:C:\\Tools\\one.exe\nsize = wide\n\
                [folder.f]\nparent = page.a\norder = 2\nname = Media\n\
                [tile.inside]\nparent = folder.f\ntarget = app:Pkg!App\nlabel = Player\n\
                [tile.play]\nparent = page.b\ntarget = builtin:lock\n";
    let (store, lines) = read(text);
    assert!(lines.is_empty(), "{lines:?}");
    let layout = resolve_start_layout(store.start(), &[]);
    assert_eq!(layout.pages[0].name, None);
    assert_eq!(layout.pages[1].name.as_deref(), Some("Play"));
    assert_eq!(labels(&layout, 0), ["one.exe", "[Media]", "example.com"]);
    assert_eq!(labels(&layout, 1), ["Lock"]);
    assert_eq!(layout.pages[0].items[0].size(), TileSize::Wide);
    let StartItem::Folder { tiles, .. } = &layout.pages[0].items[1] else {
        panic!("a folder");
    };
    assert_eq!(tiles[0].label, "Player");
    assert_eq!(tiles[0].size, TileSize::Medium);
}

#[test]
fn the_terminal_and_control_panel_tiles_are_built_in_actions_with_worded_names() {
    let (store, lines) = read(
        "[page.a]\norder = 1\n[tile.t]\nparent = page.a\ntarget = builtin:terminal\n\
         [tile.ta]\nparent = page.a\ntarget = builtin:terminal_admin\n\
         [tile.cp]\nparent = page.a\ntarget = builtin:control_panel\n",
    );
    assert!(lines.is_empty(), "{lines:?}");
    let layout = resolve_start_layout(store.start(), &[]);
    for (tile, token) in layout.tiles().zip(["terminal", "terminal_admin", "control_panel"]) {
        assert_eq!(tile.target, Some(TileTarget::Builtin(token.to_owned())), "usable: {token}");
        assert_eq!(tile.default_name, Some(DefaultName::Builtin(token.to_owned())));
    }
}

#[test]
fn a_layout_whose_pages_all_fail_shows_an_empty_page_never_the_seed() {
    let (store, lines) = read(
        "[page.a]\norder = 1\nbroken line\n[tile.x]\nparent = page.a\ntarget = builtin:lock\n",
    );
    let layout = resolve_start_layout(store.start(), &[]);
    assert_eq!(layout.pages.len(), 1);
    assert!(layout.pages[0].items.is_empty());
    assert!(
        lines.iter().any(|line| line.contains(
            "page.a: is missing or cannot be read, so the 1 record inside it is not shown"
        )),
        "{lines:?}"
    );
}

#[test]
fn bad_names_bad_parents_and_unknown_targets_are_reported_and_kept() {
    let text = "[page.a]\n[tile.my tile]\nparent = page.a\ntarget = builtin:lock\n\
                [folder.f]\nparent = folder.g\n[tile.drive]\nparent = page.a\ntarget = C:\\Tools\\x.exe\n\
                [tile.none]\nparent = page.a\n";
    let (store, lines) = read(text);
    let joined = lines.join("\n");
    assert!(
        joined.contains("[tile.my tile]") || joined.contains("tile.my tile: is not a usable name"),
        "{joined}"
    );
    assert!(
        joined.contains("folder.f: is inside folder.g; folders sit on pages and in tabs only"),
        "{joined}"
    );
    assert!(
        joined.contains("target 'C:\\Tools\\x.exe' has no kind; write path:C:\\Tools\\x.exe"),
        "{joined}"
    );
    assert!(
        joined.contains("tile.none: has no target; the tile shows as unavailable"),
        "{joined}"
    );
    let layout = resolve_start_layout(store.start(), &[]);
    // The unreadable targets keep their slots, unavailable.
    assert_eq!(layout.pages[0].items.len(), 2);
    assert!(
        layout.pages[0]
            .items
            .iter()
            .all(|item| matches!(item, StartItem::Tile(tile) if tile.target.is_none()))
    );
}

#[test]
fn a_launcher_tile_holds_its_place_and_hides_while_its_launcher_is_gone() {
    let text =
        "[page.a]\n[tile.t]\nparent = page.a\ntarget = config:launcher.Terminal\nsize = small\n";
    let (store, _) = read(text);
    let present = [launcher("launcher.terminal", "Terminal", "wt.exe")];
    let layout = resolve_start_layout(store.start(), &present);
    assert_eq!(labels(&layout, 0), ["Terminal"]);
    assert_eq!(layout.pages[0].items[0].size(), TileSize::Small);
    let gone = resolve_start_layout(store.start(), &[]);
    assert!(gone.pages[0].items.is_empty());
}

#[test]
fn one_unreadable_step_sets_its_whole_routine_aside() {
    let text = "[page.a]\n[tile.r]\nparent = page.a\ntarget = routine.work\n\
                [routine.work]\nname = Start work\n\
                [routine_step.work.one]\norder = 1\nkind = open\ntarget = path:C:\\Dev\n\
                [routine_step.work.two]\norder = 2\nkind = hive\n\
                [routine_step.ghost.one]\nkind = wait\nmilliseconds = 10\n";
    let (store, lines) = read(text);
    let joined = lines.join("\n");
    assert!(
        joined.contains("routine.work: is not used: its step two cannot be read"),
        "{joined}"
    );
    assert!(
        joined.contains("belongs to routine.ghost, which does not exist"),
        "{joined}"
    );
    let layout = resolve_start_layout(store.start(), &[]);
    let StartItem::Tile(tile) = &layout.pages[0].items[0] else {
        panic!("a tile");
    };
    assert_eq!(tile.label, "Start work");
    assert_eq!(tile.target, None);
}

#[test]
fn a_command_that_sets_a_key_twice_or_cannot_say_what_it_runs_is_not_used() {
    let text = "[command.a]\nkind = run\nprogram = cargo\nargument.1 = build\nargument.1 = test\n\
                [command.b]\nkind = run\nprogram = cargo\nwindow = sideways\n\
                [command.c]\nkind = open\ntarget = path:C:\\Dev\\hexway\n";
    let (store, lines) = read(text);
    let joined = lines.join("\n");
    assert!(
        joined.contains("command.a: sets argument.1 twice"),
        "{joined}"
    );
    assert!(
        joined.contains("command.b: window cannot be read"),
        "{joined}"
    );
    let commands: Vec<&str> = store
        .start()
        .commands
        .iter()
        .map(|command| command.name.as_str())
        .collect();
    assert_eq!(commands, ["hexway"]);
}

#[test]
fn start_records_in_config_ini_are_named_as_misplaced() {
    let lines = report_lines(
        "config.ini",
        FilePolicy::ConfigFile,
        vec![Diagnostic::new(
            9,
            DiagnosticKind::RecordInConfigFile {
                name: "tile.x".to_owned(),
            },
        )],
    );
    assert_eq!(
        lines,
        [
            "hexway: config.ini line 9: unknown section [tile.x] (Start tiles live in settings.ini); ignored"
        ]
    );
    let hive = report_lines(
        "config.ini",
        FilePolicy::ConfigFile,
        vec![Diagnostic::new(
            3,
            DiagnosticKind::RecordInConfigFile {
                name: "hive.x".to_owned(),
            },
        )],
    );
    assert_eq!(
        hive,
        [
            "hexway: config.ini line 3: unknown section [hive.x] (hives live in settings.ini); ignored"
        ]
    );
}
