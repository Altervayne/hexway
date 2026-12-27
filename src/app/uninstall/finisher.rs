//! Finishing an uninstall from a folder on another drive than `%TEMP%`. The
//! running uninstaller cannot move itself across drives, so it leaves a copy
//! of itself in `%TEMP%` and starts it with its own process id and the
//! install folder. The copy waits for the uninstaller to end, then deletes
//! the program in that folder only when its bytes are its own, and the
//! folder only when it is empty: whatever its arguments say, the most it can
//! ever remove is an identical copy of itself and an empty folder. Setup's
//! next run sweeps the copy from `%TEMP%`.

// -- Std Imports --
use std::ffi::OsString;
use std::path::{Path, PathBuf};
use std::process::ExitCode;
use std::time::Duration;

// -- Crate Imports --
use super::system_hands::is_link;
use crate::config::HEXWAY_PROGRAM;
use crate::platform::{start_program_with, wait_for_process_end};

/// The argument that runs the finisher, then the uninstaller's process id
/// and the install folder.
pub const FINISH_ARGUMENT: &str = "--finish-uninstall";

/// How long the finisher waits for the uninstaller to end: without a limit,
/// since the uninstaller's last page stays open as long as the person
/// leaves it, and a finisher that gave up would leave the program behind.
const WAIT_LIMIT: Duration = Duration::MAX;

/// The names the uninstaller's program can have in the install folder: its
/// own, and the one it takes when it cannot leave.
const OWN_NAMES: [&str; 2] = [HEXWAY_PROGRAM, "hexway-uninstalled.exe"];

/// Windows' error when a rename crosses drives.
const ERROR_NOT_SAME_DEVICE: i32 = 17;

/// Move `own_program`, running, out of `folder` into `%TEMP%`; whether a copy
/// there finishes removing both instead. One that can do neither stays in
/// the folder, under a name no later install writes.
pub(super) fn leave_install_folder(own_program: &Path, folder: &Path) -> bool {
    // A running program can be renamed though not deleted; Windows' temp
    // cleanup removes the copy later.
    let aside = std::env::temp_dir().join(format!("hexway-uninstall-{}.exe", std::process::id()));
    let Err(error) = std::fs::rename(own_program, aside) else {
        return false;
    };
    let finishes = error.raw_os_error() == Some(ERROR_NOT_SAME_DEVICE) && start_finisher(own_program, folder);
    if !finishes {
        let _ = std::fs::rename(own_program, folder.join(OWN_NAMES[1]));
    }
    finishes
}

/// Copy `own_program` into `%TEMP%` and start the copy to finish the
/// uninstall of `folder`. Returns whether it started.
fn start_finisher(own_program: &Path, folder: &Path) -> bool {
    let process_id = std::process::id();
    let finisher = std::env::temp_dir().join(format!("hexway-uninstall-{process_id}.exe"));
    if std::fs::copy(own_program, &finisher).is_err() {
        return false;
    }
    match start_program_with(&finisher, &std::env::temp_dir(), &finisher_arguments(process_id, folder)) {
        Ok(_) => true,
        Err(refused) => {
            eprintln!("hexway: the uninstall's finisher did not start: {refused:?}");
            let _ = std::fs::remove_file(finisher);
            false
        }
    }
}

/// The finisher's arguments, after its program: its own, the uninstaller's
/// process id and the install folder.
fn finisher_arguments(process_id: u32, folder: &Path) -> [OsString; 3] {
    [OsString::from(FINISH_ARGUMENT), OsString::from(process_id.to_string()), folder.as_os_str().to_owned()]
}

/// Whether `folder` holds nothing but `own`, the running uninstaller, which
/// the finisher removes with the folder.
pub(super) fn holds_only_own(folder: &Path, own: &Path) -> bool {
    let Ok(entries) = std::fs::read_dir(folder) else {
        return false;
    };
    let names: Vec<_> = entries.flatten().map(|entry| entry.file_name()).collect();
    matches!(names.as_slice(), [name] if Some(name.as_os_str()) == own.file_name())
}

/// `hexway.exe --finish-uninstall <process id> <folder>`, from `%TEMP%`.
pub fn finish_uninstall(process_id: u32, folder: PathBuf) -> ExitCode {
    let _ = std::env::set_current_dir(std::env::temp_dir());
    if !wait_for_process_end(process_id, WAIT_LIMIT) {
        return ExitCode::FAILURE;
    }
    let own = std::env::current_exe().and_then(std::fs::read);
    match own {
        Ok(own) if finish_in(&folder, &own) => ExitCode::SUCCESS,
        _ => ExitCode::FAILURE,
    }
}

/// Delete in `folder` the program whose bytes are `own`, then the folder
/// when that left it empty. Returns whether the folder is gone.
fn finish_in(folder: &Path, own: &[u8]) -> bool {
    if std::fs::symlink_metadata(folder).map_or(true, |metadata| is_link(&metadata) || !metadata.is_dir()) {
        return false;
    }
    for name in OWN_NAMES {
        let program = folder.join(name);
        if std::fs::read(&program).is_ok_and(|bytes| bytes == own) {
            let _ = std::fs::remove_file(&program);
        }
    }
    // Never recursive: a folder still holding anything stays.
    std::fs::remove_dir(folder).is_ok()
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::{WAIT_LIMIT, finish_in, finisher_arguments, holds_only_own};
    use crate::app::launch_mode::{LaunchMode, launch_mode};
    use crate::app::uninstall::scratch_harness::ScratchFolder;
    use std::ffi::OsString;
    use std::path::PathBuf;
    use std::time::Duration;

    #[test]
    fn the_finisher_waits_for_the_uninstaller_without_a_limit() {
        assert_eq!(WAIT_LIMIT, Duration::MAX, "the longest limit, which waits without one");
    }

    #[test]
    fn the_finisher_s_arguments_read_back_as_its_launch_with_a_folder_holding_spaces() {
        let folder = PathBuf::from("D:\\Jeux et Apps \u{e9}\\Hexway");
        let program = OsString::from(r"C:\Users\Someone\AppData\Local\Temp\hexway-uninstall-4242.exe");
        let launch = launch_mode([program].into_iter().chain(finisher_arguments(4242, &folder)));
        assert_eq!(launch, LaunchMode::FinishUninstall { process_id: 4242, folder });
    }

    #[test]
    fn a_same_length_decoy_is_never_taken_for_the_finisher_s_own_image() {
        let scratch = ScratchFolder::new("finisher_decoy");
        let folder = scratch.path.join("Hexway");
        std::fs::create_dir_all(&folder).expect("scratch");
        std::fs::write(folder.join("hexway.exe"), b"own imagf").expect("same length, one byte off");
        assert!(!finish_in(&folder, b"own image"));
        assert_eq!(std::fs::read(folder.join("hexway.exe")).expect("kept"), b"own imagf");
    }

    #[test]
    fn only_the_running_program_alone_counts_as_holding_nothing_else() {
        let scratch = ScratchFolder::new("finisher_only_own");
        let folder = scratch.path.join("Hexway");
        std::fs::create_dir_all(&folder).expect("scratch");
        let own = folder.join("hexway.exe");
        std::fs::write(&own, b"own").expect("scratch");
        assert!(holds_only_own(&folder, &own));
        assert!(!holds_only_own(&folder, &folder.join("other.exe")), "another name");
        std::fs::write(folder.join("notes.txt"), b"mine").expect("scratch");
        assert!(!holds_only_own(&folder, &own));
        assert!(!holds_only_own(&scratch.path.join("Gone"), &own));
    }

    #[test]
    fn the_finisher_removes_only_a_copy_of_itself_and_an_empty_folder() {
        let scratch = ScratchFolder::new("finisher");
        let folder = scratch.path.join("Hexway");
        std::fs::create_dir_all(&folder).expect("scratch");
        std::fs::write(folder.join("hexway.exe"), b"own image").expect("scratch");
        std::fs::write(folder.join("notes.txt"), b"mine").expect("scratch");
        assert!(!finish_in(&folder, b"own image"), "a file of the person's keeps the folder");
        assert!(!folder.join("hexway.exe").exists() && folder.join("notes.txt").exists());
        std::fs::write(folder.join("hexway-uninstalled.exe"), b"another program").expect("scratch");
        std::fs::remove_file(folder.join("notes.txt")).expect("scratch");
        assert!(!finish_in(&folder, b"own image"), "bytes not its own stay");
        assert!(folder.join("hexway-uninstalled.exe").exists());
        std::fs::write(folder.join("hexway-uninstalled.exe"), b"own image").expect("scratch");
        assert!(finish_in(&folder, b"own image"));
        assert!(!folder.exists());
        assert!(!finish_in(&scratch.path.join("Elsewhere"), b"own image"), "nothing there");
        let linked = scratch.path.join("Linked");
        let target = scratch.path.join("Target");
        std::fs::create_dir_all(&target).expect("scratch");
        std::fs::write(target.join("hexway.exe"), b"own image").expect("scratch");
        scratch.junction(&linked, &target);
        assert!(!finish_in(&linked, b"own image") && target.join("hexway.exe").exists(), "a link is never followed");
    }
}
