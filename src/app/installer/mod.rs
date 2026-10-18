//! `hexway-setup.exe`: installs Hexway for the person running it, from the
//! copy of `hexway.exe` it carries, in `%LOCALAPPDATA%\Programs\Hexway` or a
//! folder they pick; updates or repairs the installed one wherever it is, or
//! puts back an older version behind a confirm. One Setup at a time: a
//! second one brings the first forward and ends. A damaged payload shows as
//! such before anything else; Setup run elevated says so and installs
//! nothing; an install whose drive is not there says so instead of making a
//! second one. The window is always premium and Corridor, in the language
//! Windows shows unless the person switches it; Setup never reads
//! `settings.ini`. The work runs on a worker; the window draws and answers.

// Submodules.
mod driver;
mod facts;
mod folder_checks;
mod folder_choice;
mod folder_rules;
mod install_search;
mod job;
mod link_hands;
mod link_plan;
mod outside_places;
mod payload;
mod quitting;
mod run_record;
mod setup_report;
mod sign_in;
mod staging;
mod steps;
#[cfg(test)]
mod steps_harness;
#[cfg(test)]
mod steps_tests;
mod system_hands;
#[cfg(test)]
mod system_run_tests;
mod versions;
mod work;

// -- Std Imports --
use std::process::ExitCode;

// -- Crate Imports --
use crate::app::installer_window::{WindowLook, run_installer_window};
use crate::config::BarStyle;
use crate::locale::{Catalog, choose_language};
use crate::platform::{
    ComApartment, SetupLock, bring_installer_forward, default_install_folder, enable_per_monitor_dpi_awareness,
    preferred_ui_languages,
};
use crate::render::theme::Palette;
use crate::ui::{InstallerModel, InstallerPage, InstallerProgram};
use driver::SetupDriver;
use facts::{SetupPlaces, gather};
use folder_checks::places_now;
use install_search::{Found, find_install};
use payload::checked_payload;

/// Run Setup until its window closes.
pub fn run_setup() -> ExitCode {
    let Some(_lock) = SetupLock::take() else {
        bring_installer_forward();
        return ExitCode::SUCCESS;
    };
    if let Err(error) = enable_per_monitor_dpi_awareness() {
        eprintln!("hexway: Setup cannot open its window: {error}");
        return ExitCode::FAILURE;
    }
    let Some(default_folder) = default_install_folder() else {
        eprintln!("hexway: Windows names no folder for this account's programs, so Setup cannot install");
        return ExitCode::FAILURE;
    };
    // The Start menu entry is read through the shell's link object.
    let _apartment = ComApartment::enter_single_threaded();
    let windows_language = choose_language(None, &preferred_ui_languages()).tag;
    let catalog = Catalog::bundled(windows_language).unwrap_or_else(Catalog::english);
    let payload = checked_payload();
    let setting = SetupPlaces::new(&default_folder, places_now());
    let facts = match payload {
        Some(payload) => {
            let found = find_install(&setting.places, &setting.default_folder);
            let folder = match &found {
                Found::Install(folder) => folder.clone(),
                Found::Unreachable(_) | Found::Nothing => setting.default_folder.clone(),
            };
            let mut facts = gather(payload, folder, &setting);
            if let Found::Unreachable(folder) = found {
                facts.shown.unreachable = Some(folder.display().to_string());
            }
            facts
        }
        None => facts::damaged(&setting),
    };
    let model = InstallerModel {
        program: InstallerProgram::Setup,
        flow: facts.flow,
        page: if payload.is_some() { InstallerPage::First } else { InstallerPage::Damaged },
        facts: facts.shown.clone(),
    };
    let look = WindowLook { catalog, style: BarStyle::Premium, palette: Palette::CORRIDOR };
    let opened = run_installer_window(model.clone(), look, |poster| {
        SetupDriver::new(payload, facts, model, poster, windows_language)
    });
    match opened {
        Ok(_) => ExitCode::SUCCESS,
        Err(error) => {
            eprintln!("hexway: Setup's window could not open: {error}");
            ExitCode::FAILURE
        }
    }
}
