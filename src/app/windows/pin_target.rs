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
//! pin and the healing of a stored one share. Pinning a window to Start adds
//! a tile of that same pin (`start_tile`).

// -- Crate Imports --
use super::app_lookup::{AppLookup, FRAME_HOST, relaunch_of};
use super::identity::{CommandLine, app_user_model_id, normalized_path, program_path, read_command};
use super::model::WindowEntry;
use super::squirrel::squirrel_stub;
use crate::config::{LayoutEdit, TileTarget};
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

/// The tile pinning a window to Start adds: what pinning it to the bar pins,
/// as a medium tile labelled `label` on Start's first page.
pub(in crate::app) fn start_tile(pinned: PinTarget, label: String) -> LayoutEdit {
    LayoutEdit::Pin {
        target: pinned.target,
        target_path: pinned.target_path,
        label,
        page: 0,
        cell: None,
    }
}

/// Whether `path` names a program wherever it runs from: a drive path, a
/// network path, or one rooted in a `%VAR%`. A bare name or a URI is not.
fn is_rooted(path: &str) -> bool {
    let bytes = path.as_bytes();
    let drive = bytes.len() >= 3 && bytes[0].is_ascii_alphabetic() && bytes[1] == b':' && matches!(bytes[2], b'\\' | b'/');
    drive || path.starts_with("\\\\") || (path.starts_with('%') && path[1..].contains('%'))
}
