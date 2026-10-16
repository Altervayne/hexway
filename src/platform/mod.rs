//! The Win32 boundary. Together with `render`, one of the two places that import
//! the `windows` crate and write `unsafe`. Everything in `ui`, `app`, and
//! `config` works against the safe types and functions re-exported here; raw
//! `HWND`s, `SHAppBarMessage`, and the message pump never leak into them.

// -- Std Imports --
use std::error::Error as StandardError;
use std::fmt::{self, Display, Formatter};

// -- Windows Imports --
use windows::Win32::Foundation::GetLastError;
use windows::Win32::System::SystemInformation::GetLocalTime;

// Submodules.
mod activation_messages;
mod appbar;
mod appbar_autohide;
mod appbar_direct;
mod appbar_landing;
mod appbar_negotiation;
mod fullscreen;
mod argument_quoter;
mod bounded_wait;
mod callback_guard;
mod clipboard;
mod com;
mod consent;
mod deferred_operation;
mod drop_target;
mod file_dialog;
mod file_move;
mod folder_watch;
mod foreign;
mod held_chord;
mod hotkey;
mod image_codec;
mod image_decode;
mod image_pixels;
mod input;
mod input_language;
mod input_messages;
mod key_capture;
mod installed_apps;
mod key_decode;
mod languages;
mod launch;
mod media;
mod message_loop;
mod metrics;
mod monitor;
mod motion_settings;
mod mouse_activation;
mod own_icon;
mod mouse_decode;
mod network;
mod nonclient_mouse;
mod path_probe;
mod power_status;
mod picture_rules;
mod presentation;
mod reassert_budget;
mod region_calendar;
mod reserved_messages;
mod run_at_sign_in;
mod save_dialog;
mod screen_identity;
mod session;
mod session_end;
mod shell_change;
mod shell_icon;
mod single_instance;
mod sound;
mod system_caret;
mod system_panel;
mod system_event;
mod taskbar;
mod time_zone;
mod tray;
mod window;
mod window_class;
mod window_commands;
mod window_frame;
mod window_procedure;
mod window_region;
mod window_roles;
mod window_state;
mod win_key;
mod worker_wakeup;

// Re-exported safe boundary API: the layers above touch these, never windows-rs.
pub use appbar::{AppbarReservation, hold_appbar_reasserts, reserve_appbar_space};
pub use appbar_autohide::PopOutRefusal;
pub use fullscreen::{follow_fullscreen, set_marked_fullscreen};
pub use window_region::{cursor_position, mouse_button_held};
pub use clipboard::{copy_text, paste_text};
pub use drop_target::{DragHover, DropTargetRegistration, take_drag_hover};
pub use com::{ComApartment, OleSession};
pub use consent::{ConsentCapability, ConsentEntry, ConsentWatch, read_consent};
pub use crate::config::expand_environment_variables;
pub use file_dialog::{PickKind, PickerWords, pick_path, pick_picture};
pub use file_move::{MoveRefused, rename_keeping_others};
pub use folder_watch::{FolderWatcher, WatchPurpose, WatchedChanges};
#[cfg(test)]
pub use foreign::WindowFlags;
pub use foreign::{
    Activation, Foreground, ForeignWindow, PlaceFrame, PlaceOutcome, PlaceState, PlaceTarget, PostedRequest,
    ProcessFacts, QuietOutcome, SavedPlacement, ThumbnailLink, WindowChange, WindowIdentity, WindowOwner,
    WindowReading, WindowSnapshot, maximize_in_front, minimize_quietly, restore_quietly, snapshot_windows,
    stack_behind, WindowWatch, accepts_messages, allow_foreground, bring_forward, enumerate_windows, foreground,
    is_hexway_window, place_window, process_facts, read_window, request_close, request_minimize,
    return_focus, take_window_changes, window_icon, window_identity, window_owner, window_process,
};
pub use held_chord::forget_hotkey_chord;
pub use hotkey::{EscapeHotkey, HotkeyError, HotkeyRegistration, WinKeyMaskChord, probe_hotkey, take_pressed_hotkeys};
pub use win_key::{WinChord, WinChordMods, WinKeyConfig, WinKeyHook, take_pressed_win_chords};
pub use image_codec::import_picture;
pub use image_decode::{decode_art, decode_picture};
pub use image_pixels::ImagePixels;
pub use input::{Key, KeyEvent, KeyModifiers, MouseButton, MouseEvent, PhysicalPoint, PointerKind, PointerModifiers, RawKey};
pub use input_language::{InputLanguage, foreground_input_language};
pub use installed_apps::{EnumerationEnd, InstalledApp, enumerate_installed_apps};
pub use languages::preferred_ui_languages;
pub use launch::{HiddenExit, LaunchOutcome, LaunchRequest, LaunchWindow, launch, launch_hidden_watched};
#[cfg(test)]
pub use media::ArtReading;
pub use media::{
    MediaAction, MediaReading, MediaSessions, PlaybackState, SessionReading, TimelineReading, system_ticks,
};
pub use message_loop::{CloseSource, WindowEventHandler, request_exit, run_message_loop};
pub use metrics::{CpuLoadSampler, NetworkRate, NetworkThroughputSampler, sample_system_memory_load};
pub use monitor::{Monitor, ScreenRectangle, active_monitor, enumerate_monitors};
pub use motion_settings::{animations_enabled, caret_blink_half_period, double_click_time, message_duration};
pub use own_icon::{OwnIcon, icon_sides};
pub use network::{
    Connectivity, LinkKind, NetworkList, NetworkReading, RadioAnswer, RadioKind, RadioReading, RadioState, Radios,
};
pub use path_probe::{PathPresence, probe_path};
#[cfg(test)]
pub use power_status::BatteryReading;
pub use power_status::{PowerMode, PowerNotifications, PowerReading, power_mode, read_power_status};
pub use picture_rules::{PictureFit, PictureRefusal};
pub use presentation::presenting_now;
pub use region_calendar::regional_format;
pub use run_at_sign_in::{SIGN_IN_RUN, hexway_command, read_run_value, write_run_value};
pub use save_dialog::{SaveWords, pick_save_path};
pub use screen_identity::{ScreenIdentity, screen_identity};
pub use session::{lock_workstation, sign_out};
pub use session_end::set_session_end_action;
pub use shell_change::ShellChangeRegistration;
pub use shell_icon::{IconPass, IconResult, IconSource, shell_icon};
pub use single_instance::{finish_starting, hand_over_to_running_hexway};
pub use sound::{
    AudioDevices, AudioMixer, AudioOutput, MixerReading, Nudge, OutputFault, OutputKind, OutputReading,
};
pub use system_event::SystemEvent;
pub use system_panel::{SystemPanel, open_system_panel};
pub use taskbar::{TaskbarShowWatch, announce_taskbar_to_apps, hide_shown_taskbars, hidden_taskbar_front};
pub use taskbar::{hide_windows_taskbars, machine_guid, own_process, process_runs, set_taskbar_state, show_windows_taskbars};
pub use taskbar::{taskbar_badges_shown, taskbar_state, windows_build, windows_taskbar_depths, windows_taskbar_edges, windows_taskbar_hidden, windows_taskbar_process};
pub use win_key::{start as start_win_key_hook, set_config as set_win_key_config};
pub use time_zone::WindowsZones;
pub(crate) use tray::{BadgeSnapshot, TrayHost, TrayIconCopy, TrayOrder, TraySnapshot, deliver_tray_gesture, press_thumb_button};
pub(crate) use tray::{TRAY_THREAD_NAMES, resolved_program};
pub use window::{PhysicalSize, TimerId, Window, WindowHandle, enable_per_monitor_dpi_awareness};
pub use window_commands::SystemCommand;
pub use window_frame::{CaptionButton, CaptionHitMap};
pub use window_roles::{
    create_bar_window, create_chip_window, create_drag_window, create_flyout_window,
    create_host_window, create_outline_window, create_popup_window, create_settings_window,
    create_card_window, create_shadow_window, create_status_window, create_volume_window,
};
pub use worker_wakeup::{WakeupPostError, WorkerMessage, WorkerPoster};

// ##############
// # Local time #
// ##############

/// The local wall-clock time and date, as safe components. `std` has no
/// local-time API, so the platform boundary provides this and `app` hands it on.
pub struct LocalTime {
    pub hour: u8,
    pub minute: u8,
    pub second: u8,
    pub day: u8,
    /// 1 for January.
    pub month: u8,
    /// 0 for Sunday.
    pub day_of_week: u8,
    pub year: u16,
}

/// The current local time. Infallible: `GetLocalTime` always returns a value.
pub fn current_local_time() -> LocalTime {
    // SAFETY: returns this thread's local wall-clock time.
    let system_time = unsafe { GetLocalTime() };
    LocalTime {
        hour: system_time.wHour as u8,
        minute: system_time.wMinute as u8,
        second: system_time.wSecond as u8,
        day: system_time.wDay as u8,
        month: system_time.wMonth as u8,
        day_of_week: system_time.wDayOfWeek as u8,
        year: system_time.wYear,
    }
}

// ###########
// # Helpers #
// ###########

/// The most recent Win32 thread-error code, for attaching to error variants.
pub(super) fn most_recent_error_code() -> u32 {
    // SAFETY: GetLastError only reads this thread's last-error value.
    unsafe { GetLastError().0 }
}

// #########
// # Error #
// #########
//
// The platform boundary's error enum. Every fallible Win32 call surfaces here as
// a variant carrying enough diagnostic detail (the Win32 error code) without
// exposing any windows-rs type upward. Composes into `crate::Error`.

#[derive(Debug)]
pub enum Error {
    MonitorEnumerationFailed(u32),
    MonitorInformationUnavailable(u32),
    NoMonitorsAvailable,
    DpiAwarenessConfigurationFailed(u32),
    WindowClassRegistrationFailed(u32),
    WindowCreationFailed(u32),
    AppbarRegistrationFailed,
    TimerRegistrationFailed(u32),
    MessageLoopFailed(u32),
    SignOutFailed(u32),
    ClipboardFailed(u32),
    WorkstationLockFailed(u32),
    SystemPanelFailed(u32),
}

impl Display for Error {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        match self {
            Error::MonitorEnumerationFailed(error_code) => write!(
                formatter,
                "monitor enumeration failed (win32 error 0x{error_code:08X})"
            ),
            Error::MonitorInformationUnavailable(error_code) => write!(
                formatter,
                "monitor information unavailable (win32 error 0x{error_code:08X})"
            ),
            Error::NoMonitorsAvailable => write!(formatter, "no monitors available"),
            Error::DpiAwarenessConfigurationFailed(error_code) => write!(
                formatter,
                "dpi awareness configuration failed (win32 error 0x{error_code:08X})"
            ),
            Error::WindowClassRegistrationFailed(error_code) => write!(
                formatter,
                "window class registration failed (win32 error 0x{error_code:08X})"
            ),
            Error::WindowCreationFailed(error_code) => write!(
                formatter,
                "window creation failed (win32 error 0x{error_code:08X})"
            ),
            Error::AppbarRegistrationFailed => write!(formatter, "appbar registration failed"),
            Error::TimerRegistrationFailed(error_code) => write!(
                formatter,
                "timer registration failed (win32 error 0x{error_code:08X})"
            ),
            Error::MessageLoopFailed(error_code) => write!(
                formatter,
                "message loop failed (win32 error 0x{error_code:08X})"
            ),
            Error::SignOutFailed(error_code) => write!(
                formatter,
                "sign out failed (win32 error 0x{error_code:08X})"
            ),
            Error::ClipboardFailed(error_code) => write!(
                formatter,
                "clipboard access failed (win32 error 0x{error_code:08X})"
            ),
            Error::WorkstationLockFailed(error_code) => write!(
                formatter,
                "workstation lock failed (win32 error 0x{error_code:08X})"
            ),
            Error::SystemPanelFailed(error_code) => write!(
                formatter,
                "the panel did not open (win32 error 0x{error_code:08X})"
            ),
        }
    }
}

impl StandardError for Error {}

// ##############
// # Line guard #
// ##############

#[cfg(test)]
mod tests {
    // Each file holds one Win32 concern; the cap counts the lines above a
    // file's test module, for every `.rs` file under this directory.
    const MAXIMUM_CODE_LINES_PER_FILE: usize = 300;

    #[test]
    fn every_platform_file_stays_within_the_line_cap() {
        crate::line_cap::assert_code_lines_within("src/platform", MAXIMUM_CODE_LINES_PER_FILE);
    }
}
