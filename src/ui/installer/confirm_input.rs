//! The footer's buttons and the inline confirms they open. A confirm opens
//! with its focus and ring on the safe answer; a click opens it under the
//! pointer, so it arms only after the double-click time and a frame, and an
//! Enter that opened it must come up before anything accepts it. Backing out
//! of removing the settings unticks the box and stays on the page. A primary
//! button a click pressed remembers its spot, so the second click of a
//! double click is ignored on the next page.

// -- Std Imports --
use std::time::Duration;

// -- Crate Imports --
use super::InstallerView;
use super::confirm::ConfirmId;
use super::input::{GUARD_TIME, InstallerOutcome, Via};
use super::model::InstallerPage;
use super::target::{ButtonId, CheckId, InstallerAction, Target};
use crate::render::LogicalPoint;
use crate::ui::start::Arming;

impl InstallerView {
    /// A footer button.
    pub(super) fn press_button(&mut self, id: ButtonId, via: Via) -> InstallerOutcome {
        let progress = match &self.model.page {
            InstallerPage::Progress(progress) => Some(progress.failure.is_some()),
            _ => None,
        };
        let action = match id {
            ButtonId::Begin => {
                self.guard_primary(id, via);
                self.begin()
            }
            ButtonId::InstallAgain => InstallerAction::InstallAgain,
            ButtonId::Next | ButtonId::ChangeTools => {
                self.guard_primary(id, via);
                self.show_tools(true);
                InstallerAction::None
            }
            ButtonId::Back => {
                self.show_tools(false);
                InstallerAction::None
            }
            ButtonId::Anyway => return self.open_confirm(ConfirmId::Older, via),
            ButtonId::End => return self.open_confirm(ConfirmId::End, via),
            // While a run goes on, Cancel asks first; once it stopped on a
            // failure, it gives up.
            ButtonId::Cancel if progress == Some(false) => return self.open_confirm(ConfirmId::Cancel, via),
            ButtonId::Cancel | ButtonId::Close if progress == Some(true) => InstallerAction::Stop,
            ButtonId::Cancel | ButtonId::Close => InstallerAction::Leave,
            ButtonId::Finish => InstallerAction::Finish { open_now: self.choices.open_now },
            ButtonId::TryAgain => {
                self.guard_primary(id, via);
                InstallerAction::TryAgain
            }
            ButtonId::DownloadPage => InstallerAction::OpenDownloadPage,
            ButtonId::OpenFolder => InstallerAction::OpenFolder,
            ButtonId::OpenTaskbarSettings => InstallerAction::OpenTaskbarSettings,
            ButtonId::Uninstall if self.choices.remove_settings => return self.open_confirm(ConfirmId::Remove, via),
            ButtonId::Uninstall => {
                self.guard_primary(id, via);
                InstallerAction::Uninstall { remove_settings: false }
            }
        };
        InstallerOutcome::action(action)
    }

    /// Begin the run with the boxes as the pages show them.
    fn begin(&self) -> InstallerAction {
        let choices = self.choices;
        InstallerAction::Begin {
            start_with_windows: choices.start_with_windows,
            start_menu: choices.start_menu,
            desktop: choices.desktop,
            modules: choices.modules,
            delete_history: choices.delete_history,
        }
    }

    /// Show the modules page, or the first page again, from its top
    /// with nothing focused.
    fn show_tools(&mut self, tools: bool) {
        self.choices.tools = tools;
        self.scroll = 0.0;
        self.focus = None;
        self.focus_visible = false;
        self.confirm = None;
        self.choices.sheet = false;
    }

    /// Remember where a primary button a click pressed sits, for the guard.
    fn guard_primary(&mut self, id: ButtonId, via: Via) {
        self.guard_target(Target::Button(id), via, GUARD_TIME);
    }

    /// Remember where `target`, which a click pressed, sits, and ignore a
    /// press there for `time`.
    pub(super) fn guard_target(&mut self, target: Target, via: Via, time: Duration) {
        if !via.pointer {
            return;
        }
        if let Some(bounds) = self.box_of(target) {
            let center = LogicalPoint { x: (bounds.left + bounds.right) / 2.0, y: (bounds.top + bounds.bottom) / 2.0 };
            self.guard = Some((via.began + time, center));
        }
    }

    /// Open confirm `id`, its focus and ring on the safe answer. A click
    /// opens it under the pointer, so it arms after the double-click time
    /// and a frame; an Enter that opened it must come up first.
    pub(super) fn open_confirm(&mut self, id: ConfirmId, via: Via) -> InstallerOutcome {
        let arming = if via.pointer {
            Arming::begin_under_pointer(via.began, self.double_click)
        } else {
            Arming::begin(via.began, via.enter)
        };
        self.confirm = Some((id, arming));
        self.focus = Some(Target::ConfirmNo);
        self.focus_visible = true;
        InstallerOutcome::redraw(true)
    }

    /// Back out of the open confirm: removing the settings unticks the box
    /// and stays on the page.
    pub(super) fn close_confirm(&mut self) -> InstallerOutcome {
        let Some((id, _)) = self.confirm.take() else {
            return InstallerOutcome::redraw(false);
        };
        self.focus = Some(match id {
            ConfirmId::Remove => {
                self.choices.remove_settings = false;
                self.choices.sheet = false;
                Target::Check(CheckId::RemoveSettings)
            }
            id => Target::Button(id.opened_by()),
        });
        InstallerOutcome::redraw(true)
    }

    /// The open confirm accepted, when it armed before the input began.
    pub(super) fn accept_confirm(&mut self, via: Via) -> InstallerOutcome {
        let Some((id, arming)) = self.confirm.as_mut() else {
            return InstallerOutcome::redraw(false);
        };
        if !arming.is_armed(via.began) {
            return InstallerOutcome::redraw(false);
        }
        let id = *id;
        self.confirm = None;
        self.focus = None;
        InstallerOutcome::action(match id {
            ConfirmId::Cancel => InstallerAction::Stop,
            ConfirmId::End => InstallerAction::EndHexway,
            ConfirmId::Older => {
                let modules = self.choices.modules;
                InstallerAction::Begin {
                    start_with_windows: false,
                    start_menu: false,
                    desktop: false,
                    modules,
                    delete_history: false,
                }
            }
            ConfirmId::Remove => InstallerAction::Uninstall { remove_settings: true },
        })
    }
}
