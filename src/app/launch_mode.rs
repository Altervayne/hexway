//! How a launch of `hexway.exe` runs, from its arguments: Hexway itself,
//! the windowless `--restore-shell`, the uninstaller (`--uninstall`, with
//! `--quiet` for no window), or the uninstall's finisher in `%TEMP%`. All but
//! the first run before any window exists and never meet a running Hexway as
//! another launch would. Any other argument starts Hexway as usual. Also
//! what a launch of `hexpick.exe` asks for: the loupe, or Hexspan.

// -- Std Imports --
use std::ffi::OsString;
use std::path::PathBuf;

// -- Crate Imports --
use crate::app::uninstall::FINISH_ARGUMENT;
use crate::config::{MEASURE_ARGUMENT, QUIET_ARGUMENT, UNINSTALL_ARGUMENT};
use crate::platform::ModuleVerb;

/// The argument that puts the Windows taskbar back and ends.
const RESTORE_SHELL: &str = "--restore-shell";

/// How this launch runs.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum LaunchMode {
    Normal,
    RestoreShell,
    /// Uninstall this copy; `quiet` with no window, keeping the settings.
    Uninstall { quiet: bool },
    /// Finish the uninstall of `folder` once the uninstaller with this
    /// process id has ended.
    FinishUninstall { process_id: u32, folder: PathBuf },
    /// The finisher's argument with others that do not read: the launch
    /// ends at once, never starting Hexway from `%TEMP%`.
    BrokenFinish,
}

/// How `arguments` (the program's own first) ask this launch to run.
pub fn launch_mode(arguments: impl IntoIterator<Item = OsString>) -> LaunchMode {
    let words: Vec<String> = arguments.into_iter().skip(1).map(|word| word.to_string_lossy().into_owned()).collect();
    let is = |word: &String, argument: &str| word.eq_ignore_ascii_case(argument);
    match words.as_slice() {
        [word] if is(word, RESTORE_SHELL) => LaunchMode::RestoreShell,
        [word] if is(word, UNINSTALL_ARGUMENT) => LaunchMode::Uninstall { quiet: false },
        [word, quiet] if is(word, UNINSTALL_ARGUMENT) && is(quiet, QUIET_ARGUMENT) => {
            LaunchMode::Uninstall { quiet: true }
        }
        [word, process_id, folder] if is(word, FINISH_ARGUMENT) => match process_id.parse() {
            Ok(process_id) if !folder.is_empty() => LaunchMode::FinishUninstall { process_id, folder: PathBuf::from(folder) },
            _ => LaunchMode::BrokenFinish,
        },
        [word, ..] if is(word, FINISH_ARGUMENT) => LaunchMode::BrokenFinish,
        _ => LaunchMode::Normal,
    }
}

/// What a launch of `hexpick.exe` asks for, from its `arguments` (the
/// program's own first): Hexspan for the measure argument alone, as the
/// Hexspan shortcut passes it, the loupe for anything else.
pub fn hexpick_verb(arguments: impl IntoIterator<Item = OsString>) -> ModuleVerb {
    let words: Vec<OsString> = arguments.into_iter().skip(1).collect();
    match words.as_slice() {
        [word] if word.to_string_lossy().eq_ignore_ascii_case(MEASURE_ARGUMENT) => ModuleVerb::Measure,
        _ => ModuleVerb::Pick,
    }
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::{LaunchMode, hexpick_verb, launch_mode};
    use crate::platform::ModuleVerb;
    use std::ffi::OsString;
    use std::path::PathBuf;

    fn mode(words: &[&str]) -> LaunchMode {
        launch_mode(words.iter().map(OsString::from))
    }

    #[test]
    fn hexpick_opens_hexspan_for_the_measure_argument_alone_and_the_loupe_otherwise() {
        let verb = |words: &[&str]| hexpick_verb(words.iter().map(OsString::from));
        assert_eq!(verb(&["hexpick.exe", "--measure"]), ModuleVerb::Measure);
        assert_eq!(verb(&["hexpick.exe", "--MEASURE"]), ModuleVerb::Measure);
        assert_eq!(verb(&["hexpick.exe"]), ModuleVerb::Pick);
        assert_eq!(verb(&["hexpick.exe", "--measure", "now"]), ModuleVerb::Pick);
        assert_eq!(verb(&["--measure"]), ModuleVerb::Pick, "the program's own name is never an argument");
    }

    #[test]
    fn only_the_restore_argument_alone_runs_the_restore() {
        assert_eq!(mode(&["hexway.exe", "--restore-shell"]), LaunchMode::RestoreShell);
        assert_eq!(mode(&["hexway.exe", "--RESTORE-SHELL"]), LaunchMode::RestoreShell);
        assert_eq!(mode(&["hexway.exe"]), LaunchMode::Normal);
        assert_eq!(mode(&["hexway.exe", "--restore-shell", "now"]), LaunchMode::Normal);
        assert_eq!(mode(&["--restore-shell"]), LaunchMode::Normal, "the program's own name is never an argument");
    }

    #[test]
    fn the_uninstaller_runs_from_exactly_the_commands_the_apps_entry_holds() {
        assert_eq!(mode(&["hexway.exe", "--uninstall"]), LaunchMode::Uninstall { quiet: false });
        assert_eq!(mode(&["hexway.exe", "--Uninstall", "--QUIET"]), LaunchMode::Uninstall { quiet: true });
        assert_eq!(mode(&["hexway.exe", "--quiet", "--uninstall"]), LaunchMode::Normal);
        assert_eq!(mode(&["hexway.exe", "--uninstall", "--quiet", "now"]), LaunchMode::Normal);
        assert_eq!(mode(&["hexway.exe", "--uninstall", "--restore-shell"]), LaunchMode::Normal);
        assert_eq!(mode(&["--uninstall"]), LaunchMode::Normal, "the program's own name is never an argument");
    }

    #[test]
    fn the_finisher_runs_with_a_process_id_and_a_folder_only() {
        let finish = mode(&["hexway-uninstall-7.exe", "--finish-uninstall", "4242", r"D:\Apps\Hexway"]);
        assert_eq!(finish, LaunchMode::FinishUninstall { process_id: 4242, folder: PathBuf::from(r"D:\Apps\Hexway") });
        assert_eq!(mode(&["x.exe", "--finish-uninstall", "soon", r"D:\Apps\Hexway"]), LaunchMode::BrokenFinish);
        assert_eq!(mode(&["x.exe", "--finish-uninstall", "4242"]), LaunchMode::BrokenFinish);
        assert_eq!(mode(&["x.exe", "--finish-uninstall"]), LaunchMode::BrokenFinish);
        assert_eq!(mode(&["x.exe", "--finish-uninstall", "4242", ""]), LaunchMode::BrokenFinish);
        assert_eq!(mode(&["x.exe", "--Finish-Uninstall", "1", "a", "b"]), LaunchMode::BrokenFinish, "never Hexway");
    }
}
