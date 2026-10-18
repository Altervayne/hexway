//! `hexway-setup.exe`: installs Hexway for the person running it, in
//! `%LOCALAPPDATA%\Programs\Hexway`, from the copy of `hexway.exe` it
//! carries; updates or repairs an installed one, or puts back an older
//! version behind a confirm. One Setup at a time: a second one brings the
//! first forward and ends. A damaged payload shows as such before anything
//! else; Setup run elevated says so and installs nothing. The window is
//! always premium and Corridor, in the language Windows shows unless the
//! person switches it; Setup never reads `settings.ini`. The work runs on a
//! worker; the window draws and answers.

// Submodules.
mod driver;
mod facts;
mod payload;
mod quitting;
mod sign_in;
mod staging;
mod steps;
#[cfg(test)]
mod steps_tests;
mod system_hands;
mod versions;
mod work;

// -- Std Imports --
use std::process::ExitCode;

// -- Crate Imports --
use crate::app::installer_window::{WindowLook, run_installer_window};
use crate::config::BarStyle;
use crate::locale::{Catalog, choose_language};
use crate::platform::{
    ComApartment, SetupLock, bring_installer_forward, enable_per_monitor_dpi_awareness, install_folder,
    preferred_ui_languages,
};
use crate::render::theme::Palette;
use crate::ui::{InstallerModel, InstallerPage, InstallerProgram};
use driver::SetupDriver;
use facts::gather;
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
    let Some(folder) = install_folder() else {
        eprintln!("hexway: Windows names no folder for this account's programs, so Setup cannot install");
        return ExitCode::FAILURE;
    };
    let _apartment = ComApartment::enter_single_threaded();
    let windows_language = choose_language(None, &preferred_ui_languages()).tag;
    let catalog = Catalog::bundled(windows_language).unwrap_or_else(Catalog::english);
    let payload = checked_payload();
    let facts = match payload {
        Some(payload) => gather(payload, folder),
        None => facts::damaged(folder),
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
