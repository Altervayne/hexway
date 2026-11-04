//! `AppState`: owns the live settings, render device, Start, workers, bars and the
//! hidden host window, and builds a bar on every screen the settings give one.

// Submodules.
mod account;
mod account_edits;
mod actions;
mod apps_list;
mod arranger;
mod arranger_notices;
mod bar_history;
mod bar_instance;
mod breath_timer;
mod group_timer;
mod builtin_runs;
mod bar_menu;
mod bar_other_buttons;
mod bar_plan;
#[cfg(test)]
mod bar_plan_tests;
mod bar_spec;
mod calendar;
mod chip_place;
mod close_routing;
mod command_content;
mod drag_hover;
mod drag_window;
mod event_handler;
mod flyout;
mod flyout_actions;
mod flyout_choices;
mod flyout_input;
mod held_ids;
mod hexpick_files;
mod hive_capture;
mod hive_capture_panel;
mod hive_extras;
mod hive_card;
mod hive_changes;
mod hive_hotkeys;
mod hive_menu;
mod hive_naming;
#[cfg(test)]
mod hive_naming_tests;
mod hive_outlines;
mod hive_progress;
mod hive_put_back;
mod hive_rebuild;
mod hive_rebuild_ask;
#[cfg(test)]
mod hive_rebuild_ask_tests;
mod hive_screens;
mod hive_state;
mod hive_switch;
mod hive_flyout_words;
mod hive_words;
mod hive_view;
mod hotkey_sync;
mod imagery;
mod imagery_work;
mod language;
mod launch_serve;
mod launch_watch;
mod launches;
#[cfg(test)]
mod line_guard;
mod live_settings;
mod metrics;
mod own_window_entry;
mod picture_words;
mod pictures;
mod placement;
mod placement_screens;
mod pop_out;
mod print_screen_key;
mod quit;
mod pointer_input;
mod preview_hold;
mod preview_surface;
mod preview_thumbnails;
mod previews;
mod reconcile;
mod routines;
mod settings_effects;
mod render_recovery;
mod run_ask_rules;
mod run_asks;
#[cfg(test)]
mod run_asks_tests;
mod run_chip;
mod run_words;
mod runs;
mod screen_tool;
mod screens;
mod session_actions;
mod settings_commits;
mod settings_hotkeys;
mod settings_input;
mod settings_keys;
mod settings_instance;
mod settings_lifecycle;
mod settings_model;
mod settings_outcomes;
mod settings_sources;
mod settings_surface;
mod settings_walk;
mod settings_window;
mod settings_windows;
mod setup;
mod shell_restart;
mod shortcut_registry;
mod start_actions;
#[cfg(test)]
mod start_actions_tests;
mod start_close;
mod start_edits;
mod start_frame;
mod start_hotkey;
mod start_icon_trim;
mod start_input;
mod start_instance;
mod start_lifecycle;
mod start_runs;
mod start_scale;
mod start_windows;
mod startup;
mod status;
mod surface_exit;
mod takeover;
mod tick_work;
mod timers;
mod topology;
mod tray;
mod unmatched_monitors;
mod watch_menu;
mod watch_restart;
mod watches;
mod wide_rows;
mod window_click_check;
mod window_clicks;
mod window_facts;
mod window_launch;
mod window_order;
mod window_pins;
mod window_start_pin;
mod window_tracking;
mod win_key;
mod window_view;

// -- Std Imports --
use std::{cell::RefCell, rc::Rc, time::Duration};

// -- Crate Imports --
use super::workers::WorkerSupervisor;
use crate::config::{EditLabel, History, SystemIdSource};
use crate::platform::{HotkeyRegistration, ShellChangeRegistration, WinKeyHook, WinKeyMaskChord, Window, WindowWatch};
use crate::render::{MotionScale, RenderDevice};
use {apps_list::InstalledApps, bar_instance::BarInstance, drag_window::DragWindow, flyout::FlyoutInstance};
use {hive_state::HiveState, imagery::IconState, live_settings::LiveSettings, runs::Runs};
use {settings_window::SettingsApp, start_instance::StartInstance, window_tracking::WindowTracking};

// Re-exported for `main` to load the settings into.
pub(super) use {apps_list::AppsWorker, arranger::Arranger, imagery_work::ImageryWorker, launch_serve::Launcher};
pub use live_settings::StartupSettings;
pub(super) use {calendar::AgendaWorker, setup::SetupIoWorker, status::{IndicatorsWorker, MediaWorker, NetworkWorker, SoundWorker}, window_facts::WindowFactsWorker, flyout::JumpLists};

// #############
// # App state #
// #############

/// Owns the application's live settings, render device, Start, workers, bars,
/// and host window, and is the single `WindowEventHandler` that routes events to the
/// right bar, Start, or the host by window handle. Field order is drop order.
pub struct AppState {
    /// Both settings files, what they resolve to, and the palette drawn from it,
    /// kept for the run and resolved again on every change.
    settings: LiveSettings,
    /// The language everything draws in, and why it is that one.
    language: language::Language,
    /// The screen that was primary at startup, by its identity, unless the settings
    /// name another: fixed for the run, so the main bar never follows a renumbering.
    main_screen: Option<screens::MainScreen>,
    /// From a display change until the displays settle: bars do not re-assert meanwhile.
    topology_settling: bool,
    /// A reconcile could not build a bar for a lost device: the next one builds it.
    reconcile_owed: bool,
    /// From a failure that found the render device lost until a rebuilt one replaces it.
    render_device_lost: bool,
    /// Whether Windows animates, and the caret's blink, as Windows last said.
    motion_scale: MotionScale,
    caret_blink: Option<Duration>,
    /// The surfaces on their way out, and when each is gone.
    exits: surface_exit::ExitBook,
    /// Text a paste read outside a handler, waiting for the surface it is for.
    pasted_text: Rc<RefCell<Option<(start_input::PasteTarget, String)>>>,
    /// The hotkeys' startup tries, and the failure last said.
    hotkey_retry: hotkey_sync::HotkeyRetry,
    /// Start's own undo history, apart from the settings', and where new record ids come from.
    start_history: History<EditLabel>,
    record_ids: SystemIdSource,
    /// The Windows account as last read, memory only.
    account: account::AccountSide,
    /// The installed apps, and the icons asked for and kept.
    apps: InstalledApps,
    icons: IconState,
    render_device: RenderDevice,
    /// Start: a create-once popup and its shadow window, hidden until the Start
    /// button or the hotkey opens it. Its surfaces share the one `RenderDevice`.
    start: StartInstance,
    /// The screen tools' session, its overlays and the capture worker.
    screen_tool: screen_tool::ScreenTool,
    /// The click-through window a dragged tile rides in, above Start.
    drag_window: DragWindow,
    /// Quick commands and routines: the runner and its chip, trust, history.
    runs: Runs,
    /// Other processes' windows, as the window list sees them.
    windows: WindowTracking,
    /// Hives: bindings, put-back records, the switch under way, hotkeys.
    hives: HiveState,
    /// The window list's picker, menus and overflow list: one window.
    flyout: FlyoutInstance,
    /// The status window, the sound and media it shows, and the windows watched.
    status_flyout: status::StatusFlyoutInstance,
    status: status::StatusSide,
    calendar: calendar::CalendarState,
    watches: Vec<crate::app::status::Watch>,
    /// The settings window while it is open, and its history.
    settings_app: SettingsApp,
    screens: screens::ScreenState,
    /// The Windows taskbar's place: given back first as the state drops.
    takeover: takeover::TakeoverSide,
    /// The tray role, given back before any bar goes: a bar's last appbar call reaches Explorer's tray.
    tray: tray::TraySide,
    /// The background workers: declared before `bars` and `host`, so every worker
    /// is joined before a bar or the host is destroyed and no final post reaches one.
    workers: WorkerSupervisor,
    /// The Start hotkey, registered on the host: released before the host goes.
    hotkey: Option<HotkeyRegistration>,
    /// The Windows key hook and its masking chord, the hook stopped first, both before the host.
    win_key: Option<(WinKeyHook, WinKeyMaskChord)>,
    /// The shell's change reports for the app shortcuts, on the host.
    shell_change: Option<ShellChangeRegistration>,
    /// The shell hook and the window event hooks: dropped on this thread,
    /// before the host they report to.
    window_watch: Option<WindowWatch>,
    bars: Vec<BarInstance>,
    /// The never-shown host: the workers' wakeup target and the timers' owner, made
    /// first and declared last, so it outlives every final post and appbar release.
    host: Window,
}
