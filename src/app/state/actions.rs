//! The action dispatcher: the one place a widget or hub intent becomes a side
//! effect through `platform`.

// -- Crate Imports --
use super::AppState;
use crate::config::Edit;
use crate::platform::{launch_application, lock_workstation};
use crate::ui::{QuickAction, WidgetAction};

// ###################
// # Action dispatch #
// ###################

impl AppState {
    /// Perform one widget/hub action. The single side-effect site: the bar's
    /// clicks (minus the hub toggle, handled at its click site) and the hub's key
    /// and click outcomes all route here. Every arm swallows and logs its failure
    /// so a bad launch never panics the UI. The shell launches run outside the
    /// handler; Lock pumps nothing and runs here, and a look action commits its
    /// change and applies it at once. `OpenCommandHub` is not run
    /// here: it needs the click's anchor and owning bar, so the bar's click site
    /// opens it.
    pub(super) fn dispatch_action(&mut self, action: WidgetAction) {
        match action {
            WidgetAction::None => {}
            WidgetAction::LaunchApplication { target } => {
                self.launch_outside_handler(move || {
                    if let Err(error) = launch_application(&target) {
                        eprintln!("hexway: application launch failed: {error}");
                    }
                });
            }
            WidgetAction::RunQuickAction(QuickAction::Lock) => {
                if let Err(error) = lock_workstation() {
                    eprintln!("hexway: workstation lock failed: {error}");
                }
            }
            WidgetAction::RunQuickAction(QuickAction::OpenSettings) => {
                // The Settings app opens through the shell like any other target,
                // via its `ms-settings:` protocol; no dedicated platform call.
                self.launch_outside_handler(|| {
                    if let Err(error) = launch_application("ms-settings:") {
                        eprintln!("hexway: settings launch failed: {error}");
                    }
                });
            }
            WidgetAction::RunQuickAction(QuickAction::OpenHexwayConfig) => {
                // Open Hexway's own config file in whatever the shell associates
                // with it. With no resolvable path (APPDATA unset) there is nothing
                // to open, so log and move on.
                match crate::config::default_config_path() {
                    Some(path) => self.launch_outside_handler(move || {
                        if let Err(error) = launch_application(&path.to_string_lossy()) {
                            eprintln!("hexway: config open failed: {error}");
                        }
                    }),
                    None => eprintln!("hexway: no config path to open (APPDATA unset)"),
                }
            }
            WidgetAction::RunQuickAction(QuickAction::ApplyPreset(preset)) => {
                self.commit_look(Edit::Preset(preset));
            }
            WidgetAction::RunQuickAction(QuickAction::SetBarForm(form)) => {
                self.commit_look(Edit::Form(form));
            }
            WidgetAction::RunQuickAction(QuickAction::SetBarStyle(style)) => {
                self.commit_look(Edit::BarStyle(style));
            }
            WidgetAction::OpenCommandHub => {
                // Reaching here would mean an OpenCommandHub arrived without the
                // click context needed to place the popup; ignore it rather than
                // open a hub anchored to nothing.
            }
        }
    }

    /// Run a shell launch from a message posted to the host, outside this
    /// handler call: `ShellExecuteExW` can pump messages for as long as the
    /// target takes to resolve, and inside the handler every one of them, the
    /// clock's ticks included, would be dropped.
    fn launch_outside_handler(&self, launch: impl FnOnce() + 'static) {
        if let Err(error) = self.host.handle().run_outside_handler(launch) {
            eprintln!("hexway: launch could not be scheduled: {error}");
        }
    }
}
