//! What pinning a window pins, or why it cannot: helper windows and their
//! relaunch commands, Squirrel programs, rooted paths, refusals; and that a
//! window's Start tile is stored with the target its bar pin is.

// -- Crate Imports --
use super::app_lookup::{AppLookup, pin_holds, same_pin_target};
use super::model::WindowEntry;
use super::model_tests::entry_of;
use super::pin_target::{PinRefusal, PinTarget, pin_target_of, start_tile};
use crate::config::{
    GRID_ROWS, PinStep, SystemIdSource, TileTarget, arrange_shown, pin_from_menu, resolve_start_layout,
    store_from_text,
};
use crate::platform::{InstalledApp, WindowIdentity};

const HELPER: &str = r"C:\Steam\bin\cef\steamwebhelper.exe";
const STEAM: &str = r"C:\Steam\steam.exe";

fn helper(relaunch: Option<&str>) -> WindowEntry {
    let mut entry = entry_of(1, HELPER);
    entry.identity = Some(WindowIdentity {
        app_user_model_id: Some("Valve.Steam.Client".to_owned()),
        relaunch_command: relaunch.map(str::to_owned),
        ..WindowIdentity::default()
    });
    entry
}

fn steam_shortcut() -> InstalledApp {
    InstalledApp {
        display_name: "Steam".to_owned(),
        parsing_name: r"{A77F5D77}\Steam\Steam.lnk".to_owned(),
        app_user_model_id: None,
        link_target: Some(STEAM.to_owned()),
    }
}

fn path(program: &str) -> PinTarget {
    PinTarget {
        target: TileTarget::Path(program.to_owned()),
        target_path: None,
    }
}

#[test]
fn a_squirrel_program_pins_as_its_start_app_with_the_root_stub_only_when_listed() {
    const VERSIONED: &str = r"C:\Users\a\AppData\Local\Discord\app-1.0.9266\Discord.exe";
    const STUB: &str = r"C:\Users\a\AppData\Local\Discord\Discord.exe";
    let discord = InstalledApp {
        display_name: "Discord".to_owned(),
        parsing_name: r"{F1B32785}\Discord Inc\Discord.lnk".to_owned(),
        app_user_model_id: None,
        link_target: Some(STUB.to_owned()),
    };
    let window = entry_of(7, VERSIONED);
    let lookup = AppLookup::new(std::slice::from_ref(&discord));
    assert_eq!(
        pin_target_of(&window, &lookup),
        Ok(PinTarget { target: TileTarget::App(discord.parsing_name.clone()), target_path: Some(STUB.to_owned()) })
    );
    assert_eq!(pin_target_of(&window, &AppLookup::new(&[])), Ok(path(VERSIONED)), "not listed: as before");
    let store = store_from_text(&format!("[pin.d]\norder = 1\ntarget = app:{}\ntarget_path = {STUB}\n", discord.parsing_name));
    assert!(pin_holds(&store.pins()[0], &window, &lookup), "the new pin holds its window");
    assert_eq!(
        pin_target_of(&entry_of(8, STUB), &lookup),
        Ok(PinTarget { target: TileTarget::App(discord.parsing_name.clone()), target_path: Some(STUB.to_owned()) }),
        "the stub itself: the app its shortcut runs"
    );
    let loose = entry_of(9, r"C:\Tools\tool.exe");
    assert_eq!(pin_target_of(&loose, &lookup), Ok(path(r"C:\Tools\tool.exe")), "no app-<version> folder: unchanged");
}

#[test]
fn a_stub_two_shortcuts_share_leaves_the_squirrel_pin_a_path() {
    use super::pin_target::program_pin;
    const STUB: &str = r"C:\Local\Chat\Chat.exe";
    let shortcut = |parsing: &str| InstalledApp {
        display_name: "Chat".to_owned(),
        parsing_name: parsing.to_owned(),
        app_user_model_id: None,
        link_target: Some(STUB.to_owned()),
    };
    let versioned = r"C:\Local\Chat\app-2.0.1\Chat.exe";
    assert!(program_pin(versioned, &AppLookup::new(&[shortcut(r"{A}\Chat.lnk")])).is_some());
    let shared = AppLookup::new(&[shortcut(r"{A}\Chat.lnk"), shortcut(r"{B}\Chat.lnk")]);
    assert_eq!(program_pin(versioned, &shared), None);
    assert_eq!(program_pin(STUB, &shared), None, "nor the stub itself");
}

#[test]
fn a_helper_window_with_a_relaunch_command_pins_the_program_it_names() {
    let window = helper(Some(&format!("\"{STEAM}\"")));
    let none = AppLookup::new(&[]);
    assert_eq!(pin_target_of(&window, &none), Ok(path(STEAM)));
    let installed = AppLookup::new(&[steam_shortcut()]);
    assert_eq!(
        pin_target_of(&window, &installed),
        Ok(PinTarget {
            target: TileTarget::App(steam_shortcut().parsing_name),
            target_path: Some(STEAM.to_owned()),
        }),
        "the installed shortcut that runs it"
    );
}

#[test]
fn a_pin_of_the_relaunch_program_holds_the_helper_window() {
    let window = helper(Some(STEAM));
    let lookup = AppLookup::new(&[]);
    let store = store_from_text(&format!("[pin.a]\norder = 1\ntarget = path:{STEAM}\n"));
    assert!(pin_holds(&store.pins()[0], &window, &lookup));
    let app = store_from_text(&format!(
        "[pin.b]\norder = 1\ntarget = app:{}\ntarget_path = {STEAM}\n",
        steam_shortcut().parsing_name
    ));
    assert!(pin_holds(&app.pins()[0], &window, &AppLookup::new(&[steam_shortcut()])));
    let other = store_from_text("[pin.c]\norder = 1\ntarget = path:C:\\Other\\other.exe\n");
    assert!(!pin_holds(&other.pins()[0], &window, &lookup));
}

#[test]
fn a_relaunch_program_written_with_a_variable_stays_portable_and_still_holds_its_window() {
    let written = r"%ProgramFiles%\Steam\steam.exe";
    let window = helper(Some(&format!("\"{written}\"")));
    let lookup = AppLookup::new(&[]);
    assert_eq!(pin_target_of(&window, &lookup), Ok(path(written)), "kept as written");
    let store = store_from_text(&format!("[pin.a]\norder = 1\ntarget = path:{written}\n"));
    assert!(pin_holds(&store.pins()[0], &window, &lookup), "the pin holds its own window");
    let expanded = crate::platform::expand_environment_variables(written);
    assert_ne!(expanded, written, "the variable is known here");
    let by_hand = store_from_text(&format!("[pin.b]\norder = 1\ntarget = path:{expanded}\n"));
    assert!(pin_holds(&by_hand.pins()[0], &window, &lookup), "an expanded pin holds it too");
    let shortcut = InstalledApp { link_target: Some(expanded.clone()), ..steam_shortcut() };
    let installed = AppLookup::new(&[shortcut]);
    assert_eq!(
        pin_target_of(&window, &installed).map(|pinned| pinned.target),
        Ok(TileTarget::App(steam_shortcut().parsing_name)),
        "the shortcut that runs it is found"
    );
}

#[test]
fn a_hand_pin_written_with_a_variable_is_found_for_a_window_of_its_expanded_program() {
    use crate::config::{pinned_id, same_target_text};
    let written = r"%ProgramFiles%\X\x.exe";
    let expanded = crate::platform::expand_environment_variables(written);
    let store = store_from_text(&format!("[pin.h]\norder = 1\ntarget = path:{written}\n"));
    let window = entry_of(5, &expanded);
    let target = pin_target_of(&window, &AppLookup::new(&[])).expect("its program").target;
    assert_eq!(target, TileTarget::Path(expanded.clone()));
    assert_eq!(pinned_id(&store, &target, &same_pin_target).as_deref(), Some("h"), "Unpin, not a second Pin");
    assert_eq!(pinned_id(&store, &target, &same_target_text), None, "by text alone it was missed");
    assert!(!same_pin_target(&TileTarget::Path(String::new()), &TileTarget::Path(String::new())));
}

#[test]
fn a_relaunch_program_must_be_rooted_unless_an_installed_app_runs_it() {
    let lookup = AppLookup::new(&[]);
    for loose in ["steam.exe", "steam://open/main", "Steam\\steam.exe"] {
        assert_eq!(pin_target_of(&helper(Some(loose)), &lookup), Err(PinRefusal::NoProgram), "{loose}");
    }
    for rooted in [STEAM, r"\\server\share\steam.exe", r"%ProgramFiles%\Steam\steam.exe", "C:/Steam/steam.exe"] {
        assert_eq!(pin_target_of(&helper(Some(rooted)), &lookup), Ok(path(rooted)), "{rooted}");
    }
    let named = InstalledApp { link_target: Some("steam.exe".to_owned()), ..steam_shortcut() };
    assert_eq!(
        pin_target_of(&helper(Some("steam.exe")), &AppLookup::new(&[named])).map(|pinned| pinned.target),
        Ok(TileTarget::App(steam_shortcut().parsing_name)),
        "an installed app's shortcut may name it bare"
    );
}

#[test]
fn an_unclear_relaunch_command_is_refused_as_no_program() {
    let window = helper(Some(r"C:\Program Files\App\app.exe extra"));
    assert_eq!(pin_target_of(&window, &AppLookup::new(&[])), Err(PinRefusal::NoProgram));
    let spaced = helper(Some(r"C:\Program Files (x86)\Steam\steam.exe"));
    assert_eq!(pin_target_of(&spaced, &AppLookup::new(&[])), Ok(path(r"C:\Program Files (x86)\Steam\steam.exe")));
}

#[test]
fn a_helper_window_without_a_relaunch_command_pins_its_own_program() {
    let lookup = AppLookup::new(&[]);
    assert_eq!(pin_target_of(&helper(None), &lookup), Ok(path(HELPER)));
    let plain = entry_of(2, HELPER);
    assert_eq!(pin_target_of(&plain, &lookup), Ok(path(HELPER)), "no facts: its program");
}

#[test]
fn options_or_no_program_are_refused_never_pinned_wrong() {
    let lookup = AppLookup::new(&[]);
    let web_app = helper(Some("\"C:\\Browser\\proxy.exe\" --app-id=abc"));
    assert_eq!(pin_target_of(&web_app, &lookup), Err(PinRefusal::WithOptions));
    let frame = entry_of(3, r"C:\Windows\System32\ApplicationFrameHost.exe");
    assert_eq!(pin_target_of(&frame, &lookup), Err(PinRefusal::NoProgram));
    let mut hosted = frame.clone();
    hosted.identity = Some(WindowIdentity {
        app_user_model_id: Some("Unknown.App".to_owned()),
        ..WindowIdentity::default()
    });
    assert_eq!(pin_target_of(&hosted, &lookup), Err(PinRefusal::NoProgram));
    assert_eq!(pin_target_of(&entry_of(4, ""), &lookup), Err(PinRefusal::NoProgram));
}

// #########################
// # A window's Start tile #
// #########################

const VERSIONED: &str = r"C:\Users\a\AppData\Local\Discord\app-1.0.9266\Discord.exe";
const STUB: &str = r"C:\Users\a\AppData\Local\Discord\Discord.exe";
const DISCORD: &str = r"{F1B32785}\Discord Inc\Discord.lnk";
const TOOL: &str = r"C:\Tools\tool.exe";
const TOOL_APP: &str = r"{A77F5D77}\Tool\Tool.lnk";

fn shortcut(display: &str, parsing: &str, target: &str) -> InstalledApp {
    InstalledApp {
        display_name: display.to_owned(),
        parsing_name: parsing.to_owned(),
        app_user_model_id: None,
        link_target: Some(target.to_owned()),
    }
}

/// The target and program pinning `window` stores, read back from an empty
/// store: first as its Start tile, then as its bar pin.
fn stored_tile_and_pin(window: &WindowEntry, lookup: &AppLookup) -> [(TileTarget, Option<String>); 2] {
    let pinned = pin_target_of(window, lookup).expect("pinnable");
    let store = store_from_text("");
    let edit = start_tile(pinned.clone(), "Pinned window".to_owned());
    let mut ids = SystemIdSource::new();
    let arranged = arrange_shown(store.start(), &[], &edit, GRID_ROWS, &mut ids, &[], &|_| None).expect("pinned to Start");
    let started = store.with_operations(&arranged.operations).expect("applies").0;
    let layout = resolve_start_layout(started.start(), &[]);
    let tile = layout.tiles().find(|tile| matches!(tile.target, Some(TileTarget::App(_) | TileTarget::Path(_)))).expect("the tile");
    let target = (&pinned.target, pinned.target_path.as_deref());
    let (_, steps) = pin_from_menu(&store, target, 0, (&mut ids, &[]), &same_pin_target).expect("pinned to the bar");
    let operations: Vec<_> = steps
        .into_iter()
        .flat_map(|step| match step {
            PinStep::Commit(operations) => operations,
            PinStep::Trust(_) => Vec::new(),
        })
        .collect();
    let barred = store.with_operations(&operations).expect("applies").0;
    let pin = barred.pins().first().expect("the pin");
    [
        (tile.target.clone().expect("a target"), tile.target_path.clone()),
        (pin.target.clone(), pin.target_path.clone()),
    ]
}

#[test]
fn a_squirrel_window_pins_to_start_as_its_listed_app_with_the_stub() {
    let lookup = AppLookup::new(&[shortcut("Discord", DISCORD, STUB)]);
    let [tile, pin] = stored_tile_and_pin(&entry_of(1, VERSIONED), &lookup);
    assert_eq!(tile, (TileTarget::App(DISCORD.to_owned()), Some(STUB.to_owned())), "never the versioned exe");
    assert_eq!(tile, pin, "the tile and the bar pin agree");
}

#[test]
fn a_plain_window_whose_program_one_shortcut_runs_pins_to_start_as_that_app() {
    let lookup = AppLookup::new(&[shortcut("Tool", TOOL_APP, TOOL)]);
    let [tile, pin] = stored_tile_and_pin(&entry_of(2, TOOL), &lookup);
    assert_eq!(tile, (TileTarget::App(TOOL_APP.to_owned()), Some(TOOL.to_owned())));
    assert_eq!(tile, pin, "the tile and the bar pin agree");
}

#[test]
fn a_window_no_listed_app_runs_pins_to_start_as_its_path() {
    let lookup = AppLookup::new(&[shortcut("Discord", DISCORD, STUB)]);
    let [tile, pin] = stored_tile_and_pin(&entry_of(3, TOOL), &lookup);
    assert_eq!(tile, (TileTarget::Path(TOOL.to_owned()), None));
    assert_eq!(tile, pin, "the tile and the bar pin agree");
    let unlisted = stored_tile_and_pin(&entry_of(4, VERSIONED), &AppLookup::new(&[]));
    assert_eq!(unlisted[0], (TileTarget::Path(VERSIONED.to_owned()), None), "no list yet: as before");
    assert_eq!(unlisted[0], unlisted[1]);
}
