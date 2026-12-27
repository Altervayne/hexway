//! `hexway-setup.exe`: installs Hexway for the person running it, from the
//! copy of `hexway.exe` it carries, in `%LOCALAPPDATA%\Programs\Hexway` or a
//! folder they pick; updates or repairs the installed one wherever it is, or
//! puts back an older version behind a confirm. One Setup at a time: a
//! second one brings the first forward and ends. A damaged payload shows as
//! such before anything else; Setup run elevated says so, installs nothing
//! and leaves the lock to a Setup run as the person, though it still brings
//! an open Setup forward rather than opening beside it; an install whose
//! drive is not there says so instead of making a second one. Its report opens
//! with what it found and why it refused, when it did. The window is always
//! premium and Corridor, in the language Windows shows unless the person
//! switches it; Setup never reads `settings.ini`. The work runs on a worker;
//! the window draws and answers. `--update`, which a running Hexway passes,
//! begins at once when nothing has to be asked (`unasked`).

// Submodules.
mod begin_hands;
mod driver;
mod facts;
mod facts_summary;
mod folder_checks;
mod folder_choice;
mod folder_rules;
mod hands;
mod install_search;
mod job;
mod kept_programs;
mod left_running;
mod licence_page;
mod link_hands;
mod link_plan;
mod module_evidence;
mod module_run;
mod module_settle;
mod outside_places;
mod payload;
mod quitting;
mod record_before;
mod run_links;
mod run_opening;
#[cfg(test)]
mod run_opening_tests;
mod run_quit;
mod run_record;
mod run_start;
#[cfg(test)]
mod scratch_key_harness;
mod setup_report;
mod sign_in;
mod staging;
mod staging_clean;
mod staging_error;
mod start_watch;
mod steps;
#[cfg(test)]
mod steps_harness;
#[cfg(test)]
mod steps_tests;
mod system_entry;
mod system_hands;
mod system_way_back;
#[cfg(test)]
mod system_halfway_tests;
#[cfg(test)]
mod system_hexboard_tests;
#[cfg(test)]
mod system_module_tests;
#[cfg(test)]
mod system_run_harness;
#[cfg(test)]
mod system_put_back_tests;
#[cfg(test)]
mod system_run_tests;
#[cfg(test)]
mod system_update_tests;
#[cfg(test)]
mod test_program;
mod unasked;
mod version_skip;
mod versions;
mod way_back;
mod work;

pub use kept_programs::clear_kept_programs;

// -- Std Imports --
use std::process::ExitCode;

// -- Crate Imports --
use crate::app::installer_window::{WindowLook, run_installer_window};
use crate::config::BarStyle;
use crate::app::start_with_windows::{SignInReadings, SystemSignIn};
use crate::locale::{Catalog, choose_language};
use crate::platform::{
    ComApartment, SetupLock, bring_installer_forward, default_install_folder, enable_per_monitor_dpi_awareness,
    preferred_ui_languages, runs_elevated,
};
use crate::render::theme::Palette;
use crate::ui::{InstallerModel, InstallerPage, InstallerProgram};
use driver::SetupDriver;
use facts::{SetupPlaces, gather};
use facts_summary::facts_summary;
use folder_checks::places_now;
use install_search::{Found, find_install};
use payload::checked_payload;
use unasked::{Unasked, asked_to_update, unasked};
use setup_report::{ELEVATED_REPORT_FILE_NAME, REPORT_FILE_NAME, SetupReport};

/// Run Setup until its window closes.
pub fn run_setup() -> ExitCode {
    let Some(lock) = SetupLock::take() else {
        bring_installer_forward();
        return ExitCode::SUCCESS;
    };
    // An elevated Setup only shows that it refuses, so it lets the lock go
    // at once for a Setup run as the person, and keeps a report of its own.
    let elevated = runs_elevated();
    let _lock = (!elevated).then_some(lock);
    let report_file = if elevated { ELEVATED_REPORT_FILE_NAME } else { REPORT_FILE_NAME };
    let first = format!("hexway: Setup {}", env!("CARGO_PKG_VERSION"));
    let report = SetupReport::in_file(&std::env::temp_dir(), report_file, first);
    if let Err(error) = enable_per_monitor_dpi_awareness() {
        report.note(format!("hexway: Setup cannot open its window: {error}"));
        return ExitCode::FAILURE;
    }
    let Some(default_folder) = default_install_folder() else {
        report.note("hexway: Windows names no folder for this account's programs, so Setup cannot install".to_owned());
        return ExitCode::FAILURE;
    };
    // The Start menu entry is read through the shell's link object.
    let _apartment = ComApartment::enter_single_threaded();
    let windows_language = choose_language(None, &preferred_ui_languages()).tag;
    let catalog = Catalog::bundled(windows_language).unwrap_or_else(Catalog::english);
    let payload = checked_payload();
    let setting = SetupPlaces::new(&default_folder, places_now());
    // Start with Windows' entries are read once, whatever folder is shown.
    let sign_in = SignInReadings::read(&mut SystemSignIn, true);
    if let Some(error) = &sign_in.unread {
        report.note(format!("hexway: Start with Windows cannot be read: {error}"));
    }
    let (mut facts, found) = match payload {
        Some(payload) => {
            let found = find_install(&setting.places, &setting.default_folder);
            let folder = match &found {
                Found::Install(folder, _) => folder.clone(),
                Found::Unreachable(_) | Found::Nothing => setting.default_folder.clone(),
            };
            let mut facts = gather(payload, folder, &setting, &sign_in);
            if let Found::Unreachable(folder) = &found {
                facts.shown.unreachable = Some(folder.display().to_string());
            }
            (facts, found)
        }
        None => (facts::damaged(&setting), Found::Nothing),
    };
    facts.shown.elevated = elevated;
    facts.shown.updating = asked_to_update(std::env::args_os().skip(1));
    for line in facts_summary(&facts, payload, &found) {
        report.note(line);
    }
    if payload.is_none() {
        report.note("hexway: Setup refuses: the program it carries is damaged".to_owned());
    } else if elevated {
        report.note("hexway: Setup refuses: it runs as administrator".to_owned());
    }
    let (page, begin) = match unasked(facts.flow, &facts.shown) {
        _ if payload.is_none() => (InstallerPage::Damaged, None),
        Unasked::Wait => (facts.first_page(), None),
        Unasked::Begin(action) => (InstallerPage::First, Some(action)),
        Unasked::Refuse(reason) => {
            report.note(format!("hexway: Setup updates nothing: {reason:?}"));
            (InstallerPage::NoUpdate(reason), None)
        }
    };
    let model = InstallerModel { program: InstallerProgram::Setup, flow: facts.flow, page, facts: facts.shown.clone() };
    let look = WindowLook { catalog, style: BarStyle::Premium, palette: Palette::CORRIDOR };
    let window_report = report.clone();
    let opened = run_installer_window(model.clone(), look, |poster| {
        let mut driver = SetupDriver::new(payload, facts, model, poster, windows_language, window_report);
        driver.unasked = begin;
        driver
    });
    match opened {
        Ok(_) => ExitCode::SUCCESS,
        Err(error) => {
            report.note(format!("hexway: Setup's window could not open: {error}"));
            ExitCode::FAILURE
        }
    }
}
