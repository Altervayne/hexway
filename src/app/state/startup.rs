//! Building the application state from the loaded settings, and starting it:
//! the host first, the render device, a bar on every screen the settings give
//! one (each hidden until its first frame draws), Start, the drag window and
//! the run chip; then the clock, the motion settings, the session's lock, the
//! Start hotkey and the shell's change reports. A module's own program builds
//! no bar and starts only what its tool needs (`start_module`).

// -- Std Imports --
use std::cell::RefCell;
use std::rc::Rc;

// -- Crate Imports --
use super::AppState;
use super::apps_list::InstalledApps;
use super::{bar_build::dock_hides, bar_instance::BarInstance};
use super::bar_plan::plan_bars;
use super::bar_spec::BarSpec;
use super::screens::MainScreen;
use super::drag_window::DragWindow;
use super::flyout::FlyoutInstance;
use super::hive_state::HiveState;
use super::imagery::IconState;
use super::language::Language;
use super::live_settings::{LiveSettings, StartupSettings};
use super::module_gate::started_parts;
use super::module_history::ModuleHistoryApp;
use super::runs::Runs;
use super::screens::ScreenState;
use super::settings_window::SettingsApp;
use super::start_instance::StartInstance;
use super::timers::{CLOCK_TICK, CLOCK_TIMER};
use super::unmatched_monitors::unmatched_monitor_report;
use super::window_tracking::WindowTracking;
use crate::app::carried_language::carried_language;
use crate::app::module_history::{StoreFolders, WriterHands};
use crate::app::module_presence::{InstalledModules, RecordHealth};
use crate::app::standalone::AppRole;
use crate::app::workers::WorkerSupervisor;
use crate::config::{History, StoreSource, SystemIdSource};
use crate::error::Error;
use crate::platform::{Monitor, ShellChangeRegistration, Window, read_power_status, say_auto_hide_holders, trace_start};
use crate::render::{MotionScale, RenderDevice};

impl AppState {
    /// Build the application state and its bars from the loaded settings, each
    /// bar hidden until `start` draws it, around `host`, made first. A monitor
    /// section naming no connected monitor is reported with the connected device
    /// names.
    pub fn new(
        host: Window,
        monitors: Vec<Monitor>,
        startup: StartupSettings,
        role: AppRole,
        installed: InstalledModules,
    ) -> Result<AppState, Error> {
        if monitors.is_empty() {
            return Err(crate::platform::Error::NoMonitorsAvailable.into());
        }

        let render_device = RenderDevice::new()?;
        trace_start("render device", String::new);

        if let Some(report) = unmatched_monitor_report(&startup.config_file, &monitors) {
            eprintln!("{report}");
        }
        let screens = ScreenState::new();
        let known = screens.known(&monitors, startup.session.store().screens());
        let main_screen = MainScreen::of(&known);
        let settings = LiveSettings::new(startup, &known, main_screen.as_ref());
        // A first run speaks the language Setup carried until the first-run
        // file takes it.
        let first_run = settings.session.store().source() == StoreSource::Absent;
        let carried = if first_run { carried_language() } else { None };
        let language = Language::new(&settings.effective.language, carried);
        // A module's own program docks no bar.
        let plan = if role.is_module() { Default::default() } else { plan_bars(&[], &known, &settings.effective.bars) };
        let power = read_power_status();
        let mut bars = Vec::with_capacity(plan.add.len());
        for bar in &plan.add {
            bars.push(BarInstance::new(
                &render_device,
                &known[bar.screen_index],
                (BarSpec::from_effective(bar, &settings.effective, (power.battery.is_some(), role.modules(installed.set))), dock_hides(bar)),
                language.catalog,
            )?);
        }

        let start = StartInstance::new(&render_device, &monitors, language.catalog)?;
        let drag_window = DragWindow::new(&render_device, &monitors)?;
        let runs = Runs::new(&render_device, &monitors)?;
        let flyout = FlyoutInstance::new(&render_device, &monitors)?;
        let status_flyout = super::status::StatusFlyoutInstance::new(&render_device, &monitors)?;
        trace_start("popups built", String::new);

        Ok(AppState {
            language,
            settings,
            role,
            modules: role.modules(installed.set),
            record_unread: installed.health == RecordHealth::Unreadable,
            main_screen,
            topology_settling: false,
            settle_keeps_start: false,
            reconcile_owed: false,
            bar_retry: Default::default(),
            render_device_lost: false,
            motion_scale: MotionScale::Full,
            caret_blink: None,
            magnify_rest: None,
            dock_watch: Default::default(),
            exits: Default::default(),
            ring: Default::default(),
            dock_step: Default::default(),
            shelf: Default::default(),
            update: Default::default(),
            update_work: Default::default(),
            pasted_text: Rc::new(RefCell::new(None)),
            hotkey_retry: Default::default(),
            start_history: History::new(),
            record_ids: SystemIdSource::new(),
            account: super::account::AccountSide::new(),
            apps: InstalledApps::default(),
            icons: IconState::default(),
            render_device,
            start,
            screen_tool: super::screen_tool::ScreenTool::new(),
            snap_editors: super::snap_editor::SnapEditors::starting(installed.set),
            entry_edits: Default::default(),
            drag_window,
            runs,
            windows: WindowTracking::default(),
            app_menus: Default::default(),
            hives: HiveState::default(),
            flyout,
            status_flyout,
            status: super::status::StatusSide::new(power, &screens.state.quiet),
            calendar: super::calendar::CalendarState::new(),
            watches: Vec::new(),
            settings_app: SettingsApp::default(),
            screens,
            takeover: Default::default(),
            tray: Default::default(),
            // A module's own program lists its own whatever the record says.
            module_history: ModuleHistoryApp::new(StoreFolders::local(), WriterHands::SYSTEM).listing(installed.set.and(role.modules(installed.set))),
            hexboard: super::hexboard::HexboardSide::starting(role, installed),
            workers: WorkerSupervisor::new(),
            hotkey: None,
            win_key: None,
            shell_change: None,
            window_watch: None,
            bars,
            glass: Default::default(),
            host,
        })
    }

    /// Read the motion settings and the power, begin the startup reveal when it
    /// is asked for, draw every bar, each showing with its first frame, and
    /// start the clock on the host. Call before the message loop; the hotkeys
    /// register in `after_started`, once this Hexway is the one that stays.
    pub fn start(&mut self) -> Result<(), Error> {
        super::icon_trace::begin();
        self.load_hexpick_session();
        self.read_motion_settings();
        self.listen_to_power();
        self.watch_session();
        self.restore_bluetooth_at_session_end();
        self.guard_taskbar();
        self.read_presenting();
        self.follow_input_language();
        self.follow_tray_role();
        self.begin_startup_reveal();
        self.follow_glass_look();
        trace_start("bars prepared", String::new);
        for index in 0..self.bars.len() {
            self.draw_bar_now(index);
        }
        trace_start("first frames", String::new);
        super::icon_trace::milestone(super::icon_trace::Milestone::FirstFrame);
        self.note_first_frame_for_rechecks();
        // Start's rows follow the main screen's work area as the bars leave it.
        self.refresh_start_rows();
        self.host
            .handle()
            .start_interval_timer(CLOCK_TIMER, CLOCK_TICK)?;
        self.shell_change = ShellChangeRegistration::register(self.host.handle());
        if self.shell_change.is_none() {
            eprintln!("hexway: installs and removals reach All apps when Start next opens");
        }
        trace_start("shell changes followed", String::new);
        Ok(())
    }

    /// This Hexway is the one that stays: register its hotkeys, trying again
    /// what fails, and start what the modules added need.
    pub fn after_started(&mut self) {
        self.hotkey_retry.tries = 0;
        self.hotkey_retry.quiet = true;
        self.sync_hotkeys();
        self.follow_retry();
        self.follow_pop_outs();
        trace_start("hotkeys registered", String::new);
        say_auto_hide_holders();
        trace_start("auto-hide holders read", String::new);
        self.offer_new_screen_notice();
        self.say_start_net(crate::config::StartNet::Clear);
        let parts = started_parts(self.modules);
        if parts.history {
            self.start_module_history();
            self.start_history_pip();
        }
        if parts.clipboard {
            self.begin_hexboard();
        }
        // A recording cut short without Hexsnap waits until it is added again.
        if parts.recovery {
            self.recover_recordings();
        }
        self.look_at_sound();
        super::setup::open_setup_and_takeover(self);
    }

    /// Start a module's own program: its tool's files, the motion settings
    /// and whether something presents, then the clock its exit check runs
    /// on. Nothing of the taskbar's starts, no worker runs until its tool
    /// asks for one, and no hotkey registers.
    pub fn start_module(&mut self) -> Result<(), Error> {
        self.load_hexpick_session();
        self.read_motion_settings();
        self.read_presenting();
        self.start_module_history();
        self.host.handle().start_interval_timer(CLOCK_TIMER, CLOCK_TICK)?;
        Ok(())
    }
}
