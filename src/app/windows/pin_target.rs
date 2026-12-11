//! What pinning a window to the bar pins, as the shell's own taskbar decides
//! it: the window's installed app, by its AppUserModelID or its program (what
//! "New window" relaunches, `relaunch_of`); for a window whose AppUserModelID
//! names no installed app, the program its relaunch command runs (the app a
//! helper process works for), kept as written so a `%VAR%` path stays
//! portable and refused unless rooted (a drive, a network path or a `%VAR%`)
//! when no installed app runs it, so a pin never runs what the search path
//! finds, and with no relaunch command its own program. That last pin
//! stands for the program, not the app: a pin of a generic host such as
//! `javaw.exe` holds every window that host runs. A pin holds a program
//! alone, so a relaunch command with options is refused, as is a window whose
//! program cannot be told; each refusal is said, never silent. A program an
//! installed app runs pins as that app (`program_pin`), the one rule a new
//! pin and the healing of a stored one share.

// -- Crate Imports --
use super::app_lookup::{AppLookup, FRAME_HOST, relaunch_of};
use super::identity::{CommandLine, app_user_model_id, normalized_path, program_path, read_command};
use super::model::WindowEntry;
use super::squirrel::squirrel_stub;
use crate::config::TileTarget;
use crate::platform::expand_environment_variables;

/// What a pin of a window holds: its target, and for an `app:` target the
/// program it falls back to and is matched by.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(in crate::app) struct PinTarget {
    pub(in crate::app) target: TileTarget,
    pub(in crate::app) target_path: Option<String>,
}

/// Why a window cannot be pinned.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(in crate::app) enum PinRefusal {
    /// Nothing says which program opens it.
    NoProgram,
    /// Its app starts with options, which a pin cannot hold.
    WithOptions,
}

/// What pinning `entry` pins.
pub(in crate::app) fn pin_target_of(
    entry: &WindowEntry,
    lookup: &AppLookup,
) -> Result<PinTarget, PinRefusal> {
    if let Some((target, _)) = relaunch_of(entry, lookup) {
        if let TileTarget::Path(program) = &target {
            if let Some(pinned) = program_pin(program, lookup) {
                return Ok(pinned);
            }
        }
        let target_path = matches!(target, TileTarget::App(_))
            .then(|| program_path(entry).to_owned())
            .filter(|path| !path.is_empty());
        return Ok(PinTarget { target, target_path });
    }
    // An AppUserModelID no installed app has: its relaunch command, else
    // its own program.
    app_user_model_id(entry).ok_or(PinRefusal::NoProgram)?;
    let relaunch = entry
        .identity
        .as_ref()
        .and_then(|identity| identity.relaunch_command.as_deref())
        .map(read_command);
    match relaunch {
        Some(CommandLine::WithOptions(_)) => Err(PinRefusal::WithOptions),
        Some(CommandLine::Unclear) => Err(PinRefusal::NoProgram),
        Some(CommandLine::Program(program)) => {
            match program_pin(program, lookup) {
                Some(pinned) => Ok(pinned),
                // A pin never runs what the search path finds.
                None if !is_rooted(program) => Err(PinRefusal::NoProgram),
                None => Ok(PinTarget {
                    target: TileTarget::Path(program.to_owned()),
                    target_path: None,
                }),
            }
        }
        None => {
            let path = program_path(entry);
            let host = normalized_path(path).ends_with(FRAME_HOST);
            (!path.is_empty() && !host)
                .then(|| PinTarget {
                    target: TileTarget::Path(path.to_owned()),
                    target_path: None,
                })
                .ok_or(PinRefusal::NoProgram)
        }
    }
}

/// The pin of the program at `program`, written as stored or as a window
/// runs it, when an installed app runs it: for a Squirrel program in its
/// versioned folder, which the next update moves, the app whose shortcut
/// runs the folder's stub, with the stub as its program; else the app whose
/// one shortcut runs the program itself, with the program as written. The
/// program falls back to its spelling, so a `%VAR%` stays, and is looked up
/// expanded. `None` when no listed app runs either.
pub(in crate::app) fn program_pin(program: &str, lookup: &AppLookup) -> Option<PinTarget> {
    let app_of = |path: &str| lookup.app_of_program(&expand_environment_variables(path));
    let squirrel = squirrel_stub(program).and_then(|stub| Some((app_of(&stub)?, stub)));
    let (app, target_path) = match squirrel {
        Some(found) => found,
        None => (app_of(program)?, program.to_owned()),
    };
    Some(PinTarget { target: TileTarget::App(app.parsing_name.clone()), target_path: Some(target_path) })
}

/// Whether `path` names a program wherever it runs from: a drive path, a
/// network path, or one rooted in a `%VAR%`. A bare name or a URI is not.
fn is_rooted(path: &str) -> bool {
    let bytes = path.as_bytes();
    let drive = bytes.len() >= 3 && bytes[0].is_ascii_alphabetic() && bytes[1] == b':' && matches!(bytes[2], b'\\' | b'/');
    drive || path.starts_with("\\\\") || (path.starts_with('%') && path[1..].contains('%'))
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::{PinRefusal, PinTarget, pin_target_of};
    use crate::app::windows::app_lookup::{AppLookup, pin_holds};
    use crate::app::windows::model::WindowEntry;
    use crate::app::windows::model_tests::entry_of;
    use crate::config::{TileTarget, store_from_text};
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
        use super::program_pin;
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
        use crate::app::windows::app_lookup::same_pin_target;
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
}
