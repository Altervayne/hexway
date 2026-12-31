//! The action dispatcher: the one place a widget or Start intent becomes a side
//! effect through `platform`.

// -- Crate Imports --
use super::AppState;
use crate::app::power_command::{PowerRun, dispatched_power, power_args};
use crate::config::{Module, ModuleSet, SnipOpens};
use crate::platform::{LaunchRequest, LaunchWindow, SystemPanel, fast_startup_on, open_system_panel};
use crate::screen_tools::{SnapKind, SnapMode};
use super::settings_lifecycle::SettingsOpening;
use super::start_close::StartClose;
use crate::app::status::privacy_page;
use crate::ui::{BoardPause, QuickAction, WidgetAction};

/// The shell's Recycle Bin.
const RECYCLE_BIN_TARGET: &str = "shell:RecycleBinFolder";
/// The known places, by the shell's own names for their folders: Explorer
/// opens each wherever this PC keeps it, and no path (whose personal folder
/// bears the account's name) ever shows.
const PERSONAL_FOLDER: &str = "shell:Profile";
const DOWNLOADS: &str = "shell:Downloads";
const DOCUMENTS: &str = "shell:Personal";
const PICTURES: &str = "shell:My Pictures";
const MUSIC: &str = "shell:My Music";
const VIDEOS: &str = "shell:My Video";
const THIS_PC: &str = "shell:MyComputerFolder";
/// Windows' own programs by their full paths: a bare name is searched for,
/// in places before Windows' own folder.
pub(super) const TASK_MANAGER: &str = "%SystemRoot%\\System32\\Taskmgr.exe";
pub(super) const FILE_EXPLORER: &str = "%SystemRoot%\\explorer.exe";
const CALCULATOR: &str = "%SystemRoot%\\System32\\calc.exe";
const SHUTDOWN: &str = "%SystemRoot%\\System32\\shutdown.exe";

// ###################
// # Action dispatch #
// ###################

impl AppState {
    /// Perform one action. The single side-effect site: the bar's clicks (minus
    /// the Start toggle, handled at its click site) and Start's runs all route
    /// here. Every arm logs its failure, so a bad launch never panics the UI.
    /// Launches go to the launcher worker; the session actions hide Start
    /// first (`account_edits`); Hexway's own settings open in their window.
    pub(super) fn dispatch_action(&mut self, action: WidgetAction) {
        let quick = match action {
            WidgetAction::None
            | WidgetAction::OpenStart
            | WidgetAction::OpenAppMenu(_)
            | WidgetAction::OpenCalendar
            | WidgetAction::OpenQuickSettings
            | WidgetAction::OpenMedia
            | WidgetAction::OpenTray
            | WidgetAction::OpenHistory
            | WidgetAction::TrayIcon(_)
            | WidgetAction::Media(_) => return,
            WidgetAction::OpenNotifications => return self.open_panel(SystemPanel::Notifications),
            // The Snip item's dot stops by the same trigger.
            WidgetAction::StopRecording if dot_click_stops(self.screen_tool.shows_dot()) => return self.toggle_snap(),
            WidgetAction::StopRecording => return,
            WidgetAction::NextKeyboardLayout => return self.next_keyboard_layout(),
            WidgetAction::CallRunChip => return self.call_run_chip(),
            WidgetAction::ShowWatched => return self.show_watched(),
            WidgetAction::OpenPrivacy(kind) => {
                let page = privacy_page(kind);
                return self.request_launch(page, LaunchRequest::open(page));
            }
            WidgetAction::RunQuickAction(quick) => quick,
        };
        if self.refuses(quick.needs()) {
            return;
        }
        match quick {
            QuickAction::Lock
            | QuickAction::SignOut
            | QuickAction::SwitchUser
            | QuickAction::Sleep
            | QuickAction::Hibernate => self.run_session_action(quick),
            QuickAction::AccountSettings => {
                self.request_launch("Windows account settings", LaunchRequest::open("ms-settings:yourinfo"));
            }
            QuickAction::OpenSettings => {
                self.request_launch("Settings", LaunchRequest::open("ms-settings:"));
            }
            // Explorer's tray commands, else Win+D and Win+R: the shell's own
            // commands would reach Hexway's tray window (`system_panel`).
            QuickAction::ShowDesktop => self.open_panel(SystemPanel::Desktop),
            QuickAction::RunDialog => self.open_panel(SystemPanel::RunDialog),
            QuickAction::Snip => {
                let opens = self.live_hexsnap_settings().capture.snip_opens;
                match snip_goes_to_hexsnap(self.modules, opens, self.screen_tool.shows_dot()) {
                    true => self.toggle_snap(),
                    false => self.request_launch("Snip", LaunchRequest::open("ms-screenclip:")),
                }
            }
            QuickAction::SnipRegion => self.toggle_snap_as(SnapKind::Photo, SnapMode::Region),
            QuickAction::SnipWindow => self.toggle_snap_as(SnapKind::Photo, SnapMode::Window),
            QuickAction::SnipScreen => self.toggle_snap_as(SnapKind::Photo, SnapMode::Screen),
            QuickAction::SnipAllScreens => self.toggle_snap_as(SnapKind::Photo, SnapMode::AllScreens),
            QuickAction::SnipText => self.toggle_snap_as(SnapKind::Photo, SnapMode::Text),
            QuickAction::SnipVideo => self.toggle_snap_as(SnapKind::Video, SnapMode::Region),
            QuickAction::Measure => self.toggle_measure(),
            QuickAction::PickColour => self.toggle_pick(),
            QuickAction::ColourHistory => self.show_colour_history(),
            QuickAction::ModuleHistory => self.open_history_from_start(),
            QuickAction::Converter => self.open_converter(None),
            QuickAction::Restart | QuickAction::ShutDown => {
                if let Some(run) = dispatched_power(quick) {
                    self.run_power(run);
                }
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
                self.request_launch("Task Manager", LaunchRequest::open(TASK_MANAGER));
            }
            QuickAction::FileExplorer => {
                self.request_launch("File Explorer", LaunchRequest::open(FILE_EXPLORER));
            }
            QuickAction::Calculator => {
                self.request_launch("Calculator", LaunchRequest::open(CALCULATOR));
            }
            QuickAction::Terminal => self.open_terminal(false),
            QuickAction::TerminalAdmin => self.open_terminal(true),
            QuickAction::ControlPanel => self.open_control_panel(),
            QuickAction::RecycleBin => {
                self.request_launch("Recycle Bin", LaunchRequest::open(RECYCLE_BIN_TARGET));
            }
            QuickAction::TrayIcons => self.open_tray_panel_by_keyboard(),
            QuickAction::TrayIcon(id) => self.select_tray_icon_from_start(id),
            QuickAction::QuietMode => self.toggle_quiet(),
            QuickAction::FocusSession => self.toggle_focus(),
            QuickAction::ReplaceTaskbar => self.open_taskbar_flow(),
            QuickAction::BringBackTaskbar => self.bring_taskbar_back(crate::app::takeover::WayBack::TurnedOff),
            QuickAction::ClipboardHistory => self.open_clipboard_history(),
            QuickAction::PauseClipboard => self.pause_board(BoardPause::UntilResumed),
            QuickAction::ResumeClipboard => self.resume_board(),
            QuickAction::EmojiPanel => self.open_panel(SystemPanel::Emoji),
            QuickAction::PersonalFolder => self.open_place(PERSONAL_FOLDER),
            QuickAction::Downloads => self.open_place(DOWNLOADS),
            QuickAction::Documents => self.open_place(DOCUMENTS),
            QuickAction::Pictures => self.open_place(PICTURES),
            QuickAction::Music => self.open_place(MUSIC),
            QuickAction::Videos => self.open_place(VIDEOS),
            QuickAction::ThisPc => self.open_place(THIS_PC),
        }
    }

    /// Open a known place by the shell's own name for it, which its launch
    /// is logged by too.
    fn open_place(&mut self, place: &'static str) {
        self.request_launch(place, LaunchRequest::open(place));
    }

    /// Open one of Windows' chord panels for the window in front: Start hands
    /// the foreground back first, and the chord goes out from a posted
    /// message, once that has happened.
    pub(super) fn open_panel(&mut self, panel: SystemPanel) {
        if matches!(panel, SystemPanel::Desktop) {
            self.note_front_asked();
        }
        self.close_start(StartClose::GiveBack);
        let scheduled = self.host.handle().run_outside_handler(move || {
            if let Err(error) = open_system_panel(panel) {
                eprintln!("hexway: {error}");
            }
        });
        match scheduled {
            Err(error) => eprintln!("hexway: the panel did not open: {error}"),
            Ok(()) if matches!(panel, SystemPanel::Desktop | SystemPanel::RunDialog) => self.watch_tray_command(),
            Ok(()) => {}
        }
    }
}

impl AppState {
    /// Run Restart or Shut down the way `run` names (`power_command`): Fast
    /// Startup is read now, only for a plain Shut down.
    pub(super) fn run_power(&mut self, run: PowerRun) {
        let (action, shifted) = run;
        let fast_startup = action == QuickAction::ShutDown && !shifted && fast_startup_on();
        let Some(arguments) = power_args(run, fast_startup) else {
            return;
        };
        match action {
            QuickAction::Restart => self.request_launch("Restart", shutdown(&arguments)),
            _ => self.request_launch("Shut down", shutdown(&arguments)),
        }
    }
}

/// Whether the Snip item goes to Hexsnap, when it is `added`: as `opens` says,
/// and always while it shows the red dot, whose click stops the recording.
fn snip_goes_to_hexsnap(added: ModuleSet, opens: SnipOpens, dot: bool) -> bool {
    added.has(Module::Hexsnap) && (dot || opens == SnipOpens::Hexsnap)
}

/// Whether a click on a bar's red dot stops the recording: only while the
/// dot shows. One clicked as its recording ends opens nothing.
fn dot_click_stops(dot: bool) -> bool {
    dot
}

/// `shutdown.exe` with `arguments`, run without a window. The tool enables its
/// own privilege.
fn shutdown(arguments: &[&str]) -> LaunchRequest {
    LaunchRequest {
        target: SHUTDOWN.to_owned(),
        arguments: arguments
            .iter()
            .map(|argument| (*argument).to_owned())
            .collect(),
        verbatim_arguments: false,
        directory: None,
        window: LaunchWindow::Hidden,
        literal: false,
    }
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::{dot_click_stops, snip_goes_to_hexsnap};
    use crate::config::{Module, ModuleSet, SnipOpens};

    #[test]
    fn a_bar_s_dot_stops_only_a_recording_that_shows_it() {
        assert!(dot_click_stops(true));
        assert!(!dot_click_stops(false), "a dot clicked as its recording ends opens nothing");
    }

    #[test]
    fn the_snip_item_stops_a_recording_whatever_it_opens() {
        let goes = |opens, dot| snip_goes_to_hexsnap(ModuleSet::NONE.with(Module::Hexsnap), opens, dot);
        assert!(goes(SnipOpens::Windows, true), "the red dot's click stops the recording");
        assert!(goes(SnipOpens::Hexsnap, true) && goes(SnipOpens::Hexsnap, false));
        assert!(!goes(SnipOpens::Windows, false), "Snipping Tool, as set");
        assert!(!snip_goes_to_hexsnap(ModuleSet::NONE, SnipOpens::Hexsnap, false), "Windows' own without Hexsnap");
    }
}
