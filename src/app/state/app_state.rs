//! The `AppState` struct itself: every part of the running application, in
//! the order they drop. Its fields are the state module's own, as they were
//! when the struct lived in `mod.rs`; each concern's methods live in the
//! state module's other files.

// -- Std Imports --
use std::{cell::RefCell, rc::Rc, time::Duration};

// -- Crate Imports --
use super::{account, bar_retry, calendar, history_edit, hotkey_sync, language, ring, screen_tool, screens, snap_editor, start_input, status, surface_exit};
use super::{apps_list::InstalledApps, bar_instance::BarInstance, drag_window::DragWindow, flyout::FlyoutInstance};
use super::glass::GlassSide;
use super::{hive_state::HiveState, imagery::IconState, live_settings::LiveSettings, runs::Runs};
use super::{settings_window::SettingsApp, start_instance::StartInstance, window_tracking::WindowTracking};
use super::{hexboard, module_history, pop_out, takeover, tray};
use crate::app::{standalone::AppRole, workers::WorkerSupervisor};
use crate::config::{EditLabel, History, ModuleSet, SystemIdSource};
use crate::platform::{HotkeyRegistration, ShellChangeRegistration, WinKeyHook, WinKeyMaskChord, Window, WindowWatch};
use crate::render::{MotionScale, RenderDevice};

// #############
// # App state #
// #############

/// Owns the application's live settings, render device, Start, workers, bars,
/// and host window, and is the single `WindowEventHandler` that routes events to the
/// right bar, Start, or the host by window handle. Field order is drop order.
pub struct AppState {
    /// Both settings files, what they resolve to, and the palette drawn from it,
    /// kept for the run and resolved again on every change.
    pub(super) settings: LiveSettings,
    /// Hexway itself, or a module's own program running its tool alone.
    pub(super) role: AppRole,
    /// The modules that run here: those added, or in a module's own program
    /// that one. Read once, as the program starts; only Hexboard may follow a
    /// record that settles within the first minute.
    pub(super) modules: ModuleSet,
    /// The install's record was not read, so `modules` goes by the programs
    /// there.
    pub(super) record_unread: bool,
    /// The language everything draws in, and why it is that one.
    pub(super) language: language::Language,
    /// The screen that was primary at startup, by its identity, unless the settings
    /// name another: fixed for the run, so the main bar never follows a renumbering.
    pub(super) main_screen: Option<screens::MainScreen>,
    /// From a display change until the displays settle: bars do not re-assert meanwhile.
    pub(super) topology_settling: bool,
    /// The display change settling began soon after Start opened over an app in exclusive
    /// fullscreen: that app leaving exclusive mode, which places Start again rather than hiding it.
    pub(super) settle_keeps_start: bool,
    /// A reconcile could not put every bar right: the next one does.
    pub(super) reconcile_owed: bool,
    /// The tries at the owed reconcile.
    pub(super) bar_retry: bar_retry::BarRetry,
    /// From a failure that found the render device lost until a rebuilt one replaces it.
    pub(super) render_device_lost: bool,
    /// Whether Windows animates, and the caret's blink, as Windows last said.
    pub(super) motion_scale: MotionScale,
    pub(super) caret_blink: Option<Duration>,
    /// What else keeps a dock's icons from growing, as last read with the motion.
    pub(super) magnify_rest: Option<crate::ui::MagnifyRest>,
    /// The surfaces on their way out, and when each is gone.
    pub(super) exits: surface_exit::ExitBook,
    /// The quick ring while it is open, and the hook that takes its keys, ended before the host.
    pub(super) ring: ring::RingSide,
    /// Text a paste read outside a handler, waiting for the surface it is for.
    pub(super) pasted_text: Rc<RefCell<Option<(start_input::PasteTarget, String)>>>,
    /// The hotkeys' startup tries, and the failure last said.
    pub(super) hotkey_retry: hotkey_sync::HotkeyRetry,
    /// Start's own undo history, apart from the settings', and where new record ids come from.
    pub(super) start_history: History<EditLabel>,
    pub(super) record_ids: SystemIdSource,
    /// The Windows account as last read, memory only.
    pub(super) account: account::AccountSide,
    /// The installed apps, and the icons asked for and kept.
    pub(super) apps: InstalledApps,
    pub(super) icons: IconState,
    pub(super) render_device: RenderDevice,
    /// Start: a create-once popup and its shadow window, hidden until the Start
    /// button or the hotkey opens it. Its surfaces share the one `RenderDevice`.
    pub(super) start: StartInstance,
    /// The screen tools' session, its overlays and the capture worker.
    pub(super) screen_tool: screen_tool::ScreenTool,
    /// The Hexsnap editor's windows, one per capture handed to it.
    pub(super) snap_editors: snap_editor::SnapEditors,
    /// The stills read for editing, and which editor holds which history entry.
    pub(super) entry_edits: history_edit::EntryEdits,
    /// The click-through window a dragged tile rides in, above Start.
    pub(super) drag_window: DragWindow,
    /// Quick commands and routines: the runner and its chip, trust, history.
    pub(super) runs: Runs,
    /// Other processes' windows, as the window list sees them.
    pub(super) windows: WindowTracking,
    /// The app each top bar names, and its window's menu.
    pub(super) app_menus: super::app_menu::AppMenus,
    /// Hives: bindings, put-back records, the switch under way, hotkeys.
    pub(super) hives: HiveState,
    /// The window list's picker, menus and overflow list: one window.
    pub(super) flyout: FlyoutInstance,
    /// The status window, the sound and media it shows, and the windows watched.
    pub(super) status_flyout: status::StatusFlyoutInstance,
    pub(super) status: status::StatusSide,
    pub(super) calendar: calendar::CalendarState,
    pub(super) watches: Vec<crate::app::status::Watch>,
    /// The settings window while it is open, and its history.
    pub(super) settings_app: SettingsApp,
    pub(super) screens: screens::ScreenState,
    /// The Windows taskbar's place: given back first as the state drops.
    pub(super) takeover: takeover::TakeoverSide,
    /// The tray role, given back before any bar goes: a bar's last appbar call reaches Explorer's tray.
    pub(super) tray: tray::TraySide,
    /// The modules' history and its writer: stopped as the state drops,
    /// beside every other worker (`quit_stops`), so what it was handed is
    /// written within the budget they share.
    pub(super) module_history: module_history::ModuleHistoryApp,
    /// The clipboard history: its watch, stopped beside the workers.
    pub(super) hexboard: hexboard::HexboardSide,
    /// The background workers, every one stopped as the state drops, before
    /// any field (`quit_stops`): each is joined, or, still busy at its
    /// deadline, let go to the process exit. One let go may post to the host
    /// after it is destroyed; Windows refuses a post to a window that is
    /// gone, the worker only says so on stderr, and the process ends next.
    pub(super) workers: WorkerSupervisor,
    /// The Start hotkey, registered on the host: released before the host goes.
    pub(super) hotkey: Option<HotkeyRegistration>,
    /// The Windows key hook and its masking chord, the hook stopped first, both before the host.
    pub(super) win_key: Option<(WinKeyHook, WinKeyMaskChord)>,
    /// The shell's change reports for the app shortcuts, on the host.
    pub(super) shell_change: Option<ShellChangeRegistration>,
    /// The shell hook and the window event hooks: dropped on this thread,
    /// before the host they report to.
    pub(super) window_watch: Option<WindowWatch>,
    /// What tells a dock that a window took or left its place.
    pub(super) dock_watch: pop_out::DockWatch,
    /// The bar the keyboard is on, and the window that holds it.
    pub(super) dock_step: super::dock_step::DockStep,
    /// The notch on the main screen's top bar, and the shelf it carries.
    pub(super) shelf: super::shelf::ShelfSide,
    /// Hexway's own update: what is known of it, and its card.
    pub(super) update: super::update::UpdateSide,
    /// What its worker was asked, and answered.
    pub(super) update_work: super::update_work::UpdateWork,
    pub(super) bars: Vec<BarInstance>,
    /// Whether windows may show glass, and what theirs shares: after every window's surface.
    pub(super) glass: GlassSide,
    /// The never-shown host: the workers' wakeup target and the timers' owner, made
    /// first and declared last, so it outlives every final post and appbar release.
    pub(super) host: Window,
}
