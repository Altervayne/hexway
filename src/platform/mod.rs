//! The Win32 boundary. Together with `render`, one of the two places that import
//! the `windows` crate and write `unsafe`. Everything in `ui`, `app`, and
//! `config` works against the safe types and functions re-exported here; raw
//! `HWND`s, `SHAppBarMessage`, and the message pump never leak into them.

// Submodules.
mod account;
mod activation_messages;
mod appbar;
mod appbar_autohide;
mod appbar_direct;
mod appbar_landing;
mod appbar_negotiation;
mod appbar_overhang;
mod apps_theme;
mod bar_band;
mod bar_band_reading;
mod frame_handles;
mod guardian;
mod fullscreen;
mod fullscreen_front;
mod argument_quoter;
mod bounded_join;
mod bounded_wait;
mod callback_guard;
mod capture;
mod capture_exclusion;
mod click_through_windows;
mod clipboard;
mod clipboard_exports;
mod clipboard_watch;
mod com;
mod consent;
mod deferred_operation;
mod drop_target;
mod error;
mod explorer_quit;
mod file_dialog;
mod file_identity;
mod file_move;
mod file_replace;
mod folder_watch;
mod foreign;
mod held_chord;
mod hotkey;
mod icon_ids;
mod icon_recheck;
mod image_codec;
mod image_decode;
mod image_pixels;
mod input;
mod input_language;
mod installer_window;
mod install;
mod input_styles;
mod installed_apps;
mod jump_lists;
mod key_legend;
mod languages;
mod last_error;
mod launch;
mod launch_environment;
mod local_time;
mod media;
mod message_loop;
mod module_hand_off;
mod metrics;
mod monitor;
mod motion_settings;
mod mouse_activation;
mod own_icon;
mod own_windows_hide;
mod network;
mod nonclient_mouse;
mod path_probe;
mod power_status;
mod picture_rules;
mod presentation;
mod print_screen;
mod print_screen_watch;
mod program_identity;
mod quit_for_setup;
mod reassert_budget;
#[cfg_attr(not(test), expect(dead_code, reason = "nothing records the screen yet"))]
mod recording;
mod region_calendar;
mod registry_read;
mod reserved_messages; mod ring_input;
mod run_at_sign_in;
mod save_dialog;
mod screen_identity;
mod seal;
mod sent_rest;
mod session;
mod session_end;
mod session_watch;
mod shell_change;
mod shell_icon;
mod shell_wait;
mod shells;
mod sign_in_task;
mod single_instance;
mod sound;
mod system_caret;
mod system_panel;
mod system_event;
mod system_messages;
mod taskbar;
mod taskbar_created;
#[cfg(test)]
mod test_swatch;
mod text_recognition;
mod time_zone;
mod tray;
mod ui_elements;
#[cfg_attr(not(test), expect(dead_code, reason = "nothing opens the video editor's player yet"))]
mod video_edit;
mod window;
mod window_class;
mod window_commands;
mod window_frame;
mod window_layering;
mod window_procedure;
mod window_region;
mod window_roles;
mod window_state;
mod win_key;
mod worker_wakeup;

// Re-exported safe boundary API: the layers above touch these, never windows-rs.
pub use appbar::{AppbarReservation, hold_appbar_reasserts, reserve_appbar_space};
pub use appbar_autohide::{PopOutRefusal, auto_hide_holders, say_auto_hide_holders};
pub use {appbar_negotiation::{BandReading, CopyReading}, appbar_overhang::window_over};
pub use apps_theme::{apps_use_light_theme, system_uses_light_theme};
pub use bar_band::{BandCause, check_bar_band};
pub use fullscreen::{exclusive_fullscreen_front, follow_fullscreen, foreground_covers_any_screen, set_marked_fullscreen};
pub use window_region::{cursor_position, mouse_button_held, set_cursor_position};
pub use capture::{
    GrabFailure, default_screenshots_folder, encode_image, flush_composition, grab_screen, hdr_screens, scale_image,
};
#[cfg_attr(test, expect(unused_imports, reason = "the recorder's tests save into a scratch folder of their own"))]
pub use capture::default_recordings_folder;
pub use capture::{existing_recordings_folder, shown_recordings_folder, shown_screenshots_folder};
pub use clipboard_exports::*;
pub use drop_target::{DragHover, DropTargetRegistration, take_drag_hover};
pub use {com::{ComApartment, OleSession}, error::Error, explorer_quit::{end_process_now, explorer_answers_quit}};
pub use consent::{ConsentCapability, ConsentEntry, ConsentWatch, consent_denied, read_consent};
pub use crate::config::expand_environment_variables;
pub use file_dialog::{PickKind, PickerWords, pick_path, pick_path_in, pick_picture};
pub use file_identity::{FileIdentity, FileLook, file_identity, find_by_file_id, volume_serial};
pub use file_move::{MoveRefused, rename_keeping_others, rename_never_replacing};
pub use file_replace::{ReplaceRefused, replace_file};
pub use folder_watch::{FolderWatcher, WatchPurpose, WatchedChanges};
pub use guardian::{GuardWake, GuardianHost, GuardianMutex, GuardianProcess, HangAnswer, HangQuestion, HangTestThread, QuestionWords, WatchedHexway, hang_ask_forced, hang_for_test, look_at_threads};
#[cfg(test)]
pub use foreign::WindowFlags;
pub use foreign::{
    Activation, Foreground, ForeignWindow, MenuWatch, PlaceFrame, PlaceOutcome, PlaceState, PlaceTarget, PostAnswer,
    PostedRequest, ProcessFacts, QuietOutcome, SavedPlacement, ThumbnailLink, WindowChange, WindowIdentity, WindowOwner,
    WindowReading, WindowSnapshot, maximize_in_front, minimize_quietly, restore_quietly, snapshot_windows,
    stack_behind, WindowWatch, accepts_messages, allow_foreground, bring_forward, enumerate_windows, foreground,
    foreign_window, has_owner_window,
    is_desktop_window, is_hexway_window, place_window, process_facts, read_window, request_close, request_minimize,
    return_focus, switch_back, take_menu_signals, take_window_changes, window_icon, window_identity, window_owner, window_process,
    minimize_async, trace_look, window_cloaked, window_hidden, window_hidden_bits, WindowHit, windows_at_freeze,
    WindowPresence, switch_target_presence, window_presence, window_presence_bits,
};
pub use foreign::{LivePeek, ShellSurfaceKind, end_any_peek, traced_foreground, traced_window_of};
pub use {held_chord::forget_hotkey_chord, mouse_activation::window_before_shell};
pub use hotkey::{EscapeHotkey, HotkeyError, HotkeyRegistration, WinKeyMaskChord, probe_hotkey, take_pressed_hotkeys};
pub use win_key::{WinChord, WinChordMods, WinKeyConfig, WinKeyHook, take_pressed_win_chords};
pub use icon_recheck::{enter_background_mode, package_full_names};
pub use image_codec::import_picture;
pub use image_decode::{decode_art, decode_capture_png, decode_capture_whole, decode_picture};
#[cfg(test)]
pub use image_decode::MAXIMUM_COPY_PIXELS;
pub use image_pixels::ImagePixels;
pub use input::{
    Key, KeyEvent, KeyModifiers, MouseButton, MouseEvent, PhysicalPoint, PointerKind, PointerModifiers, PointerShape, RawKey,
};
pub use input::key_decode::{modifiers_held, shift_held, space_held};
pub use input_language::{InputLanguage, foreground_input_language};
pub use key_legend::digit_key_legend;
pub use installed_apps::{EnumerationEnd, InstalledApp, enumerate_installed_apps};
pub use jump_lists::{
    CustomStamp, JumpRun, RecentKind, custom_stamp, read_custom, read_recent, remove_recent, run_jump_item,
};
pub use languages::preferred_ui_languages;
use last_error::most_recent_error_code;
pub use local_time::{LocalTime, current_local_time, milliseconds_since_boot};
pub use launch::{HiddenExit, LaunchOutcome, LaunchRequest, LaunchWindow, launch, launch_hidden_watched};
#[cfg(test)]
pub use media::ArtReading;
pub use media::{
    MediaAction, MediaReading, MediaSessions, PlaybackState, SessionReading, TimelineReading, system_ticks,
};
pub use message_loop::{CloseSource, WindowEventHandler, request_exit, run_message_loop};
pub use metrics::{CpuLoadSampler, NetworkRate, NetworkThroughputSampler, sample_system_memory_load};
pub use monitor::{Monitor, ScreenRectangle, active_monitor, enumerate_monitors};
pub use motion_settings::{
    animations_enabled, caret_blink_half_period, double_click_rect, double_click_time, keyboard_cues, menu_show_delay,
    message_duration,
};
pub use own_icon::{OwnIcon, OwnIconKind, icon_sides};
pub use own_windows_hide::hide_own_windows;
pub use network::{
    Connectivity, LinkKind, NetworkList, NetworkReading, RadioAnswer, RadioKind, RadioReading, RadioState, Radios,
};
pub use path_probe::{DriveKind, PathPresence, drive_kind, is_network_path, probe_path};
#[cfg(test)]
pub use power_status::BatteryReading;
pub use power_status::{PowerMode, PowerNotifications, PowerReading, power_mode, read_power_status};
pub use picture_rules::{PictureFit, PictureRefusal};
pub use presentation::{exclusive_fullscreen_now, exclusive_fullscreen_read, presenting_now};
pub use {print_screen::{PrintScreenHotkey, PrintScreenOwner, read_print_screen_owner, take_print_screen_press}, print_screen_watch::PrintScreenWatch};
pub use module_hand_off::{ModuleVerb, hand_off_verb, take_module_verbs};
pub use program_identity::{GUARDIAN, HEXPICK, HEXSNAP, HEXSPAN, HEXWAY, ProgramIdentity, set_program_identity};
pub use region_calendar::regional_format;
pub use install::{
    APPS_ENTRY_KEY, AppsEntrySnapshot, KnownPlace, ProgramStrings, Recycling, SetupLock, ShortcutFailed, StartRefused,
    apps_entry_location,
    apps_entry_uninstall_command,
    HEXWAY_FOLDER_NAME, create_private_folder, data_folders, data_folders_of, is_private_folder, default_install_folder, desktop_folder, free_space,
    installed_program_locations, known_place, program_strings, program_version, recycle_file, recycle_folder, remove_apps_entry,
    restore_apps_entry, runs_elevated, shortcut_target, snapshot_apps_entry, start_menu_programs_folder,
    start_program, start_program_with, wait_for_process_end, write_apps_entry, write_program_shortcut,
};
#[cfg(test)]
pub use install::write_shortcut;
pub use installer_window::{InstallerWindow, bring_installer_forward, create_installer_window};
pub use quit_for_setup::{RunningHexway, running_hexways, wait_for_exit};
pub use recording::{
    CapturedSound, ClickSource, ClockWake, EncoderProbe, FirstFrame, FrameClock, FrameNews, RawClick, RecordingFailure,
    RecordingSetup, RecordingStop, RingInk, RingMark, ScreenRecorder, SoundCapture, SoundDevice, SoundFailure, average_bitrate, first_frame, lower_thread_priority,
    microphone_present, performance_time, probe_video_encoders, screen_present,
};
#[cfg(test)]
pub use recording::RecordingStep;
#[cfg(test)]
pub use test_swatch::{Swatch, show_swatch};
pub use run_at_sign_in::{
    SIGN_IN_APPROVED, SIGN_IN_RUN, program_command, read_run_value, starts_program, turned_off, write_run_value,
};
pub use sign_in_task::{TaskEntry, delete_sign_in_task, read_sign_in_task, write_sign_in_task};
#[cfg(test)]
pub use run_at_sign_in::RunValue;
pub use save_dialog::{SaveKind, SaveWords, pick_save_path};
pub use screen_identity::{ScreenIdentity, screen_identity};
pub use session::{fast_startup_on, lock_workstation, sign_out, suspend, switch_user};
pub use account::{
    NameSteps, PictureStamp, PowerOffer, SessionPlace, SessionPolicies, SleepOffer, account_picture_stamp,
    pick_display_name, read_account_picture, read_display_name, read_power_offer, read_session_place,
    read_session_policies,
};
pub use sent_rest::pause_answering_sent;
pub use session_end::set_session_end_action;
pub use session_watch::{SessionWatch, session_locked};
pub use {shell_change::ShellChangeRegistration, shell_icon::{IconPass, IconResult, IconSource, shell_icon}};
pub use shell_wait::{ShellWaitEnd, wait_for_shell};
pub use shells::{DetectedShells, WINDOWS_TERMINAL_APPS, control_panel_turned_off, detect_shells};
pub use single_instance::{finish_starting, hand_over_launch, hand_over_to_running_hexway};
pub use sound::{
    AudioDevices, AudioMixer, AudioOutput, MixerReading, Nudge, OutputFault, OutputKind, OutputReading,
};
pub use system_event::SystemEvent;
pub use system_panel::{SystemPanel, open_system_panel};
pub use taskbar::{TaskbarShowWatch, TrayCommandLook, announce_taskbar_to_apps, await_tray_first, end_tray_command_look, explorer_names_taskband, hide_shown_taskbars, hidden_taskbar_front, look_at_tray_command, stop_tray_commands};
pub use taskbar::{EXEMPT_LIMIT, TaskbarRelease, TaskbarWindowFacts, await_taskbar_release, end_taskbar_exemption};
pub use taskbar::{hide_taskbar_window, show_taskbar_window, taskbar_windows_on};
pub use taskbar::{SettleLock, TASKBAR_CALL_BOUND, await_taskbar_hidden, hide_windows_taskbars, machine_guid, own_process, process_runs, set_taskbar_state, show_windows_taskbars};
pub use taskbar::{ExplorerLook, look_at_explorer, taskbar_badges_shown, taskbar_state, windows_build, windows_taskbar_depths, windows_taskbar_edges, windows_taskbar_hidden, windows_taskbar_process};
pub use win_key::{start as start_win_key_hook, set_config as set_win_key_config};
pub use text_recognition::{RecognitionError, largest_recognized_side, recognize_text};
pub use time_zone::WindowsZones;
pub(crate) use {taskbar::{probe_tray_icon, trace_probe_detail}, tray::{BadgeSnapshot, TrayHost, TrayIconCopy, TrayOrder, TraySnapshot, deliver_tray_gesture, grant_icon_owner, press_thumb_button}};
#[cfg(test)]
pub(crate) use {explorer_quit::QUIT_PING_LIMIT, tray::STOP_WAIT as TRAY_STOP_WAIT};
pub(crate) use tray::{
    TRAY_THREAD_NAMES, process_at_start, resolved_program, say_hold_tally, take_unheard_shows, trace_click, trace_jump_list, trace_menu_hold, trace_start,
};
pub use ui_elements::{ElementsError, FoundElement, element_reader};
pub use video_edit::{DecodedFrame, SoundOut, SoundSource, VideoEditFailure, VideoEditStep, VideoFacts, VideoSource, start_media};
pub use video_edit::{ExportFormat, ExportMosaic, ExportPlate, ExportRun, ExportSource, Transcode, stored_video};
pub use capture_exclusion::{other_overlay_shows, set_capture_exclusion};
pub use window::{PhysicalSize, TimerId, Window, WindowHandle, enable_per_monitor_dpi_awareness};
pub use {window_commands::SystemCommand, window_frame::{CaptionButton, CaptionHitMap}};
pub use window_roles::{
    create_bar_window, create_chip_window, create_flyout_window, create_host_window, create_popup_window,
    create_fixed_window, create_overlay_window, create_record_bar_window, create_settings_window, create_status_window,
};
pub use click_through_windows::{
    create_card_window, create_drag_window, create_outline_window, create_recording_mark_window, create_shadow_window,
    create_tip_window, create_volume_window,
};
pub use worker_wakeup::{WakeupPostError, WorkerMessage, WorkerPoster};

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
