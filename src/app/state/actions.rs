//! The action dispatcher: the one place a widget or Start intent becomes a side
//! effect through `platform`.

// -- Crate Imports --
use super::AppState;
use crate::platform::{
    LaunchRequest, LaunchWindow, SystemPanel, lock_workstation, open_system_panel, sign_out,
};
use super::settings_lifecycle::SettingsOpening;
use crate::app::status::privacy_page;
use crate::ui::{QuickAction, WidgetAction};

/// The shell's own "Show desktop" command, which also brings the windows back.
const SHOW_DESKTOP_TARGET: &str = "shell:::{3080F90D-D7AD-11D9-BD98-0000947B0257}";
/// The shell's Run dialog and its Recycle Bin.
const RUN_DIALOG_TARGET: &str = "shell:::{2559a1f3-21d7-11d4-bdaf-00c04f60b9f0}";
const RECYCLE_BIN_TARGET: &str = "shell:RecycleBinFolder";

// ###################
// # Action dispatch #
// ###################

impl AppState {
    /// Perform one action. The single side-effect site: the bar's clicks (minus
    /// the Start toggle, handled at its click site) and Start's runs all route
    /// here. Every arm logs its failure, so a bad launch never panics the UI.
    /// Launches go to the launcher worker; Lock and sign-out pump nothing and
    /// run here; Hexway's own settings open in their window.
    pub(super) fn dispatch_action(&mut self, action: WidgetAction) {
        let quick = match action {
            WidgetAction::None
            | WidgetAction::OpenStart
            | WidgetAction::OpenCalendar
            | WidgetAction::OpenQuickSettings
            | WidgetAction::OpenMedia
            | WidgetAction::OpenTray
            | WidgetAction::TrayIcon(_)
            | WidgetAction::Media(_) => return,
            WidgetAction::OpenNotifications => return self.open_panel(SystemPanel::Notifications),
            WidgetAction::OpenPrivacy(kind) => {
                let page = privacy_page(kind);
                return self.request_launch(page, LaunchRequest::open(page));
            }
            WidgetAction::RunQuickAction(quick) => quick,
        };
        match quick {
            QuickAction::Lock => {
                if let Err(error) = lock_workstation() {
                    eprintln!("hexway: workstation lock failed: {error}");
                }
            }
            QuickAction::SignOut => {
                if let Err(error) = sign_out() {
                    eprintln!("hexway: {error}");
                }
            }
            QuickAction::OpenSettings => {
                self.request_launch("Settings", LaunchRequest::open("ms-settings:"));
            }
            QuickAction::ShowDesktop => {
                self.request_launch("Show desktop", LaunchRequest::open(SHOW_DESKTOP_TARGET));
            }
            QuickAction::Snip => self.request_launch("Snip", LaunchRequest::open("ms-screenclip:")),
            QuickAction::Restart => self.request_launch("Restart", shutdown(&["/r", "/t", "0"])),
            QuickAction::ShutDown => {
                self.request_launch("Shut down", shutdown(&["/s", "/hybrid", "/t", "0"]));
            }
            QuickAction::OpenHexwayConfig => match crate::config::default_config_path() {
                // Open Hexway's own config file in whatever the shell associates
                // with it. With no path (APPDATA unset) there is nothing to open.
                Some(path) => self.request_launch(
                    "config.ini",
                    LaunchRequest::open(path.to_string_lossy().into_owned()),
                ),
                None => eprintln!("hexway: no config path to open (APPDATA unset)"),
            },
            QuickAction::OpenHexwaySettings => self.open_settings(SettingsOpening::Requested),
            QuickAction::TaskManager => {
                self.request_launch("Task Manager", LaunchRequest::open("taskmgr.exe"));
            }
            QuickAction::FileExplorer => {
                self.request_launch("File Explorer", LaunchRequest::open("explorer.exe"));
            }
            QuickAction::Calculator => {
                self.request_launch("Calculator", LaunchRequest::open("calc.exe"));
            }
            QuickAction::RecycleBin => {
                self.request_launch("Recycle Bin", LaunchRequest::open(RECYCLE_BIN_TARGET));
            }
            QuickAction::RunDialog => {
                self.request_launch("Run", LaunchRequest::open(RUN_DIALOG_TARGET));
            }
            QuickAction::TrayIcons => self.open_tray_panel_by_keyboard(),
            QuickAction::TrayIcon(id) => self.select_tray_icon_from_start(id),
            QuickAction::QuietMode => self.toggle_quiet(),
            QuickAction::FocusSession => self.toggle_focus(),
            QuickAction::ReplaceTaskbar => self.open_taskbar_flow(),
            QuickAction::BringBackTaskbar => self.bring_taskbar_back(crate::app::takeover::WayBack::TurnedOff),
            QuickAction::ClipboardHistory => self.open_panel(SystemPanel::ClipboardHistory),
            QuickAction::EmojiPanel => self.open_panel(SystemPanel::Emoji),
        }
    }

    /// Open one of Windows' chord panels for the window in front: Start hands
    /// the foreground back first, and the chord goes out from a posted
    /// message, once that has happened.
    fn open_panel(&mut self, panel: SystemPanel) {
        if self.start.visible {
            self.hide_start_now();
        }
        let scheduled = self.host.handle().run_outside_handler(move || {
            if let Err(error) = open_system_panel(panel) {
                eprintln!("hexway: {error}");
            }
        });
        if let Err(error) = scheduled {
            eprintln!("hexway: the panel did not open: {error}");
        }
    }
}

/// `shutdown.exe` with `arguments`, run without a window. The tool enables its
/// own privilege.
fn shutdown(arguments: &[&str]) -> LaunchRequest {
    LaunchRequest {
        target: "shutdown.exe".to_owned(),
        arguments: arguments
            .iter()
            .map(|argument| (*argument).to_owned())
            .collect(),
        directory: None,
        window: LaunchWindow::Hidden,
    }
}
