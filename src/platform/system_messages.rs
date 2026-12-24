//! The window procedure's system arms: display, hotkey, setting, time, power
//! and session messages, and the registered broadcasts. Each surfaces through
//! the host alone, as a noted `SystemEvent`; every other window leaves a
//! broadcast to the default processing.

// -- Windows Imports --
use windows::Win32::Foundation::{HWND, LPARAM, LRESULT, WPARAM};
use windows::Win32::UI::WindowsAndMessaging::{
    DefWindowProcW, SPI_SETWORKAREA, WM_DISPLAYCHANGE, WM_ENDSESSION, WM_HOTKEY, WM_INPUTLANGCHANGE,
    WM_POWERBROADCAST, WM_QUERYENDSESSION, WM_SETTINGCHANGE, WM_TIMECHANGE, WM_WTSSESSION_CHANGE,
};

// -- Crate Imports --
use super::apps_theme::is_colour_set_change;
use super::foreign::{is_shell_hook, receive_shell_hook};
use super::held_chord::note_hotkey_chord;
use super::hotkey::{ESCAPE_HOTKEY_ID, START_HOTKEY_ID, numbered_hotkey};
use super::hotkey_presses::note_numbered_hotkey;
use super::message_loop::with_current_handler;
use super::module_hand_off::{is_module_open, note_module_verb};
use super::motion_settings::is_animation_setting;
use super::power_status::receive_power_broadcast;
use super::print_screen::{PRINT_SCREEN_HOTKEY_ID, note_print_screen_press};
use super::quit_for_setup::is_quit_for_setup;
use super::region_calendar::is_time_or_region_change;
use super::session_end::run_session_end_action;
use super::session_watch::receive_session_change;
use super::single_instance::is_show_settings;
use super::system_event::{SystemEvent, note_system_event};
use super::taskbar_created::{is_taskbar_created, take_own_taskbar_created};
use super::taskbar::reread_taskbar_badges;
use super::window_state::is_host_window;
use super::win_key;

// ###################
// # System messages #
// ###################

/// Answer `message` when it is a system message, or `None` to leave it to
/// the default processing.
pub(super) fn handle_system_message(window: HWND, message: u32, wparam: WPARAM, lparam: LPARAM) -> Option<LRESULT> {
    let result = match message {
        WM_DISPLAYCHANGE => receive_system_broadcast(window, SystemEvent::DisplayChanged, message, wparam, lparam),
        WM_HOTKEY if wparam.0 == START_HOTKEY_ID as usize => {
            // The low word of `lparam` names the chord's modifiers.
            note_hotkey_chord((lparam.0 & 0xFFFF) as u32);
            receive_system_broadcast(window, SystemEvent::StartHotkeyPressed, message, wparam, lparam)
        }
        WM_HOTKEY if wparam.0 == ESCAPE_HOTKEY_ID as usize => {
            receive_system_broadcast(window, SystemEvent::EscapePressed, message, wparam, lparam)
        }
        WM_HOTKEY if wparam.0 == PRINT_SCREEN_HOTKEY_ID as usize => {
            note_print_screen_press();
            receive_system_broadcast(window, SystemEvent::HotkeyPressed, message, wparam, lparam)
        }
        // The masking chord the hook injects: its press granted the
        // foreground; consuming the message is all it asks.
        WM_HOTKEY if wparam.0 == win_key::WIN_KEY_MASK_HOTKEY_ID as usize => LRESULT(0),
        WM_HOTKEY if is_host_window(window) => {
            if let Some(number) = numbered_hotkey(wparam.0) {
                note_numbered_hotkey(number);
            }
            receive_system_broadcast(window, SystemEvent::HotkeyPressed, message, wparam, lparam)
        }
        WM_SETTINGCHANGE if is_animation_setting(wparam.0) => {
            receive_system_broadcast(window, SystemEvent::MotionSettingChanged, message, wparam, lparam)
        }
        WM_SETTINGCHANGE if wparam.0 as u32 == SPI_SETWORKAREA.0 => {
            receive_system_broadcast(window, SystemEvent::AppbarLayout, message, wparam, lparam)
        }
        // Windows' colour switch, ahead of the badge arm so that arm cannot
        // swallow it; the badge reread still runs on the same broadcast.
        WM_SETTINGCHANGE if is_colour_set_change(message, lparam) => {
            if is_host_window(window) && reread_taskbar_badges() {
                note_system_event(SystemEvent::TrayChanged);
            }
            receive_system_broadcast(window, SystemEvent::ColourSetChanged, message, wparam, lparam)
        }
        // Windows' badge switch: the tray's wake carries it to the bars, and
        // a time or region change in the same message is still heard.
        WM_SETTINGCHANGE if is_host_window(window) && reread_taskbar_badges() => {
            note_system_event(SystemEvent::TrayChanged);
            let time = is_time_or_region_change(message, lparam);
            let event = if time { SystemEvent::TimeChanged } else { SystemEvent::TrayChanged };
            receive_system_broadcast(window, event, message, wparam, lparam)
        }
        WM_TIMECHANGE | WM_SETTINGCHANGE if is_time_or_region_change(message, lparam) => {
            receive_system_broadcast(window, SystemEvent::TimeChanged, message, wparam, lparam)
        }
        WM_POWERBROADCAST => receive_power_broadcast(window, wparam, lparam),
        WM_WTSSESSION_CHANGE => receive_session_change(window, wparam, lparam),
        // Whichever window hears it, the indicator reads the language again.
        WM_INPUTLANGCHANGE => {
            note_system_event(SystemEvent::InputLanguageChanged);
            with_current_handler(|_| {});
            // SAFETY: default processing, which passes it on to the children.
            unsafe { DefWindowProcW(window, message, wparam, lparam) }
        }
        // Hexway never blocks a sign-out.
        WM_QUERYENDSESSION => LRESULT(1),
        WM_ENDSESSION => {
            if wparam.0 != 0 && is_host_window(window) {
                run_session_end_action();
            }
            LRESULT(0)
        }
        // Registered messages have no compile-time id, so they are matched by
        // guard. The shell hook marks its window before any guard can drop it.
        message if is_shell_hook(message) && is_host_window(window) => {
            receive_shell_hook(wparam.0, lparam);
            LRESULT(0)
        }
        message if is_show_settings(message) => {
            receive_system_broadcast(window, SystemEvent::SettingsRequested, message, wparam, lparam)
        }
        message if is_module_open(message) => {
            if is_host_window(window) {
                note_module_verb(wparam.0);
            }
            receive_system_broadcast(window, SystemEvent::ModuleOpenRequested, message, wparam, lparam)
        }
        message if is_quit_for_setup(message) => {
            receive_system_broadcast(window, SystemEvent::QuitForSetup, message, wparam, lparam)
        }
        message if is_taskbar_created(message) => {
            // Hexway's own broadcast, holding the tray role, is no Explorer
            // restart: every reservation still stands.
            if is_host_window(window) && take_own_taskbar_created() {
                return Some(LRESULT(0));
            }
            receive_system_broadcast(window, SystemEvent::ShellRestarted, message, wparam, lparam)
        }
        _ => return None,
    };
    Some(result)
}

/// Note a system broadcast or worker signal received by the host and deliver it
/// now when no handler is on the stack. Every other window hears the same
/// broadcast and leaves it to the default processing.
pub(super) fn receive_system_broadcast(
    window: HWND,
    event: SystemEvent,
    message: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    if !is_host_window(window) {
        // SAFETY: default processing for a broadcast only the host acts on.
        return unsafe { DefWindowProcW(window, message, wparam, lparam) };
    }
    note_system_event(event);
    with_current_handler(|_| {});
    LRESULT(0)
}
