//! Choosing where a fresh install goes, before the run: Change... asks the
//! window for Windows' folder picker, opening on the shown folder's parent;
//! a pick puts Hexway in a `Hexway` folder inside it and is checked at once.
//! One that passes replaces the shown folder, its facts found again (a
//! folder that holds this account's install becomes that install's
//! repair); one that fails keeps the last good folder and says why. Default
//! folder puts Setup's own back. When the install's folder cannot be
//! reached, Try again looks for it again and Install again starts a fresh
//! install in the default folder.

// -- Std Imports --
use std::path::PathBuf;

// -- Crate Imports --
use super::driver::SetupDriver;
use super::facts::gather;
use super::folder_checks::check_folder;
use super::folder_rules::final_folder;
use super::install_search::{Found, find_install};
use crate::app::installer_window::Reply;
use crate::ui::{FolderRefused, InstallerPage};

impl SetupDriver {
    /// Ask for the picker, titled `title`.
    pub(super) fn change_folder(&mut self, title: String) -> Reply {
        if self.payload.is_none() {
            return Reply::Nothing;
        }
        let start = self.facts.folder.parent().map_or_else(|| self.facts.folder.clone(), PathBuf::from);
        Reply::PickFolder { title, start }
    }

    /// The picker closed with `picked`.
    pub(super) fn take_pick(&mut self, picked: Result<Option<PathBuf>, String>) -> Reply {
        let picked = match picked {
            Ok(Some(picked)) => picked,
            Ok(None) => return Reply::Nothing,
            Err(error) => {
                self.report.note(format!("hexway: the folder picker failed: {error}"));
                return Reply::Nothing;
            }
        };
        let wanted = final_folder(&picked);
        match check_folder(&wanted, &self.facts.places, false) {
            Ok(checked) => self.use_folder(checked.folder),
            Err(refusal) => {
                let folder = wanted.display().to_string();
                self.facts.shown.refused = Some(FolderRefused { refusal, folder, shown: false });
                self.show(InstallerPage::First)
            }
        }
    }

    /// Put Setup's own folder back.
    pub(super) fn default_folder(&mut self) -> Reply {
        let folder = self.facts.default_folder.clone();
        self.use_folder(folder)
    }

    /// A fresh install in the default folder, the unreachable one left as
    /// it is.
    pub(super) fn install_again(&mut self) -> Reply {
        self.default_folder()
    }

    /// Look for the install again, its drive perhaps connected since.
    pub(super) fn look_again(&mut self) -> Reply {
        match find_install(&self.facts.places, &self.facts.default_folder) {
            Found::Install(folder, _) => self.use_folder(folder),
            Found::Unreachable(_) => self.show(InstallerPage::First),
            Found::Nothing => self.default_folder(),
        }
    }

    /// Show `folder`, its facts found again.
    fn use_folder(&mut self, folder: PathBuf) -> Reply {
        let Some(payload) = self.payload else {
            return Reply::Nothing;
        };
        let sign_in = self.facts.sign_in.clone();
        self.facts = gather(payload, folder, &self.setting(), &sign_in);
        self.show(self.facts.first_page())
    }
}
