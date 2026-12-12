// ##########
// # Hexway #
// ##########
//
// `hexway.exe`: run the restore command, the uninstaller or the uninstall's
// finisher when asked to, with no window of Hexway's at all, or a Hexway's
// guardian, with its hidden host only; otherwise run Hexway.

// A release build has no console window; a debug build keeps one for its
// diagnostics. Without a console, stderr writes are dropped, never failed.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

// -- Std Imports --
use std::process::ExitCode;

// -- Crate Imports --
use hexway::{Error, LaunchMode, finish_uninstall, guard_hexway, launch_mode, restore_shell, run_hexway, uninstall};

fn main() -> Result<ExitCode, Error> {
    match launch_mode(std::env::args_os()) {
        // The restore command touches no window and no setting and never
        // meets another Hexway: it puts the Windows taskbar back and ends.
        LaunchMode::RestoreShell => {
            restore_shell();
            Ok(ExitCode::SUCCESS)
        }
        // The uninstaller creates no host, so it never hands over to a
        // running Hexway, and a Hexway started meanwhile never hands over to
        // it.
        LaunchMode::Uninstall { quiet } => Ok(uninstall(quiet)),
        LaunchMode::FinishUninstall { process_id, folder } => Ok(finish_uninstall(process_id, folder)),
        LaunchMode::BrokenFinish => Ok(ExitCode::FAILURE),
        // The guardian's host carries its own names, so no launch of Hexway
        // ever takes it for a Hexway.
        LaunchMode::Guardian { process_id, started } => Ok(guard_hexway(process_id, started)),
        LaunchMode::BrokenGuardian => Ok(ExitCode::FAILURE),
        LaunchMode::Normal => run_hexway(false).map(|()| ExitCode::SUCCESS),
        LaunchMode::SignIn => run_hexway(true).map(|()| ExitCode::SUCCESS),
    }
}
