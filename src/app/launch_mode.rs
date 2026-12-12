//! How a launch of `hexway.exe` runs, from its arguments: Hexway itself,
//! the windowless `--restore-shell`, the uninstaller (`--uninstall`, with
//! `--quiet` for no window), the uninstall's finisher in `%TEMP%`, or the
//! guardian a Hexway starts as it takes the taskbar's place
//! (`--guardian <pid> <started>`). All but the first run before any window
//! of Hexway's exists and never meet a running Hexway as another launch
//! would. Any other argument starts Hexway as usual, marked as a start at
//! sign-in when `--sign-in` is among them.

// -- Std Imports --
use std::ffi::OsString;
use std::path::PathBuf;

// -- Crate Imports --
use crate::app::uninstall::FINISH_ARGUMENT;
use crate::config::{QUIET_ARGUMENT, UNINSTALL_ARGUMENT};

/// The argument that puts the Windows taskbar back and ends.
const RESTORE_SHELL: &str = "--restore-shell";
/// The argument that marks a start of Hexway at sign-in, as the sign-in
/// entry passes it.
pub const SIGN_IN_ARGUMENT: &str = "--sign-in";
/// The argument that runs the guardian of the Hexway it names.
const GUARDIAN_ARGUMENT: &str = "--guardian";

/// The arguments that start the guardian of the Hexway process `process_id`
/// that started at `started`.
pub(in crate::app) fn guardian_arguments(process_id: u32, started: u64) -> [String; 3] {
    [GUARDIAN_ARGUMENT.to_owned(), process_id.to_string(), started.to_string()]
}

/// How this launch runs.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum LaunchMode {
    Normal,
    /// Hexway, started at sign-in: a Hexway already running is left alone,
    /// and this launch ends without a word.
    SignIn,
    RestoreShell,
    /// Uninstall this copy; `quiet` with no window, keeping the settings.
    Uninstall { quiet: bool },
    /// Finish the uninstall of `folder` once the uninstaller with this
    /// process id has ended.
    FinishUninstall { process_id: u32, folder: PathBuf },
    /// The finisher's argument with others that do not read: the launch
    /// ends at once, never starting Hexway from `%TEMP%`.
    BrokenFinish,
    /// Watch the Hexway process `process_id` that started at `started`, and
    /// put the taskbar back if it ends holding it.
    Guardian { process_id: u32, started: u64 },
    /// The guardian's argument with others that do not read: the launch
    /// ends at once, never starting Hexway.
    BrokenGuardian,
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
        [word, process_id, started] if is(word, GUARDIAN_ARGUMENT) => match (process_id.parse(), started.parse()) {
            (Ok(process_id), Ok(started)) if process_id != 0 && started != 0 => LaunchMode::Guardian { process_id, started },
            _ => LaunchMode::BrokenGuardian,
        },
        [word, ..] if is(word, GUARDIAN_ARGUMENT) => LaunchMode::BrokenGuardian,
        _ if words.iter().any(|word| is(word, SIGN_IN_ARGUMENT)) => LaunchMode::SignIn,
        _ => LaunchMode::Normal,
    }
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::{LaunchMode, guardian_arguments, launch_mode};
    use std::ffi::OsString;
    use std::path::PathBuf;

    fn mode(words: &[&str]) -> LaunchMode {
        launch_mode(words.iter().map(OsString::from))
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

    #[test]
    fn the_sign_in_argument_marks_hexway_alone_or_among_others_in_any_case() {
        assert_eq!(mode(&["hexway.exe", "--sign-in"]), LaunchMode::SignIn);
        assert_eq!(mode(&["hexway.exe", "--SIGN-IN"]), LaunchMode::SignIn);
        assert_eq!(mode(&["hexway.exe", "now", "--Sign-In"]), LaunchMode::SignIn);
        assert_eq!(mode(&["hexway.exe", "--restore-shell", "--sign-in"]), LaunchMode::SignIn, "never the restore");
        assert_eq!(mode(&["hexway.exe", "--uninstall", "--sign-in"]), LaunchMode::SignIn, "never the uninstaller");
        assert_eq!(mode(&["x.exe", "--finish-uninstall", "--sign-in"]), LaunchMode::BrokenFinish, "never Hexway");
        assert_eq!(mode(&["hexway.exe", "--sign-in=yes"]), LaunchMode::Normal);
        assert_eq!(mode(&["--sign-in"]), LaunchMode::Normal, "the program's own name is never an argument");
    }

    #[test]
    fn the_guardian_runs_with_a_process_id_and_a_start_only_and_ends_at_once_otherwise() {
        let guardian = |process_id: u32, started: u64| LaunchMode::Guardian { process_id, started };
        assert_eq!(mode(&["hexway.exe", "--guardian", "4242", "133000000000000000"]), guardian(4242, 133_000_000_000_000_000));
        assert_eq!(mode(&["hexway.exe", "--GUARDIAN", "8", "9"]), guardian(8, 9));
        let mut started = vec!["hexway.exe".to_owned()];
        started.extend(guardian_arguments(17, 170));
        assert_eq!(launch_mode(started.into_iter().map(OsString::from)), guardian(17, 170), "what Hexway starts it with");
        for broken in [
            &["hexway.exe", "--guardian"][..],
            &["hexway.exe", "--guardian", "4242"],
            &["hexway.exe", "--guardian", "soon", "9"],
            &["hexway.exe", "--guardian", "4242", "-1"],
            &["hexway.exe", "--guardian", "0", "9"],
            &["hexway.exe", "--guardian", "4242", "0"],
            &["hexway.exe", "--guardian", "4242", "9", "--sign-in"],
        ] {
            assert_eq!(mode(broken), LaunchMode::BrokenGuardian, "never Hexway: {broken:?}");
        }
        assert_eq!(mode(&["--guardian", "4242", "9"]), LaunchMode::Normal, "the program's own name is never an argument");
    }
}
