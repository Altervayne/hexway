//! The settings the app runs on, kept live: the last good `config.ini`, the
//! `settings.ini` session, and what they resolve to against the connected
//! screens, with the palette drawn from it. The renderer's colour rules are
//! injected into the resolver here, so `config` never names a render type.

// -- Std Imports --
use std::rc::Rc;
use std::sync::{Arc, Mutex};

// -- Crate Imports --
use super::screens::{KnownScreen, MainScreen, main_away, screen_places};
use super::watch_restart::WatchRestarts;
use crate::app::settings_watch::WatchSlot;
use crate::app::request_worker::OutcomeQueue;
use crate::app::theme_choice::{DrawnPalettes, THEME_RULES, drawn_palettes, instrument_palette};
use crate::config::{
    BarRecord, ConfigFile, EffectiveSettings,
    BarContext, NetFacts, Resolved, SaveOutcome, SaveRefused, ScreenFacts, SettingsPaths,
    SettingsSession, SettingsStore, StartNet, kept_bar_message, resolve_with,
};
use crate::platform::{WatchedChanges, system_uses_light_theme};
use crate::render::theme::{GlassBar, GlassPanel, InstrumentPalette, Palette};

// ####################
// # Startup settings #
// ####################

/// What `main` loads before the app starts.
pub struct StartupSettings {
    pub config_file: ConfigFile,
    /// The bytes `config.ini` was read from, so a reload can tell a change.
    pub config_file_bytes: Option<Vec<u8>>,
    pub session: SettingsSession,
    pub paths: Option<SettingsPaths>,
}

// #################
// # Live settings #
// #################

/// The live settings and what they resolve to.
pub(super) struct LiveSettings {
    /// The last `config.ini` that applied.
    pub(super) config_file: ConfigFile,
    pub(super) config_file_bytes: Option<Vec<u8>>,
    pub(super) session: SettingsSession,
    pub(super) paths: Option<SettingsPaths>,
    pub(super) effective: EffectiveSettings,
    /// The screens the settings were last resolved against: the effective
    /// bars' screen indices point into it.
    pub(super) screens: Vec<KnownScreen>,
    pub(super) palette: Palette,
    /// What the bars draw with: `palette`, but for a look of glass.
    pub(super) bar_palette: Palette,
    /// What they draw with on glass, when the look is glass.
    pub(super) bar_glass: Option<Rc<GlassBar>>,
    /// What the menus and previews draw with on glass, the same way.
    pub(super) panel_glass: Option<Rc<GlassPanel>>,
    /// The dark-ground palette of the same look, for what lies over the
    /// screen's own content.
    pub(super) instrument_palette: InstrumentPalette,
    /// Whether Windows draws its taskbar light: the ground `mode = system`
    /// takes. Read once at startup.
    pub(super) system_uses_light: bool,
    /// Where the watch leaves the bytes it read.
    pub(super) watch_slot: WatchSlot,
    /// What the running watch wakes for: files in the settings folder, or that
    /// folder appearing in the one above it.
    pub(super) watching_for: Option<WatchedChanges>,
    /// The restarts spent on watches that ended on their own.
    pub(super) watch_restarts: WatchRestarts,
    /// Where the writer leaves what its saves did.
    pub(super) save_outcomes: OutcomeQueue<SaveOutcome>,
    /// Every save problem already reported, so each is said once.
    pub(super) reported_save_problems: Vec<String>,
    /// Why the writer last refused to save, until a save lands.
    pub(super) writer_refusal: Option<SaveRefused>,
    /// What the net did to keep Start reachable, last resolve.
    pub(super) net: StartNet,
    /// Hexway replaces the Windows taskbar: the net keeps the status modules.
    pub(super) status_net: bool,
    /// The resolver lines last printed, so a line is printed when it appears,
    /// not on every resolve.
    shown_reports: Vec<String>,
}

impl LiveSettings {
    pub(super) fn new(
        startup: StartupSettings,
        screens: &[KnownScreen],
        main: Option<&MainScreen>,
    ) -> LiveSettings {
        let StartupSettings {
            config_file,
            config_file_bytes,
            session,
            paths,
        } = startup;
        let system_uses_light = system_uses_light_theme();
        let resolved = resolve_live(&config_file, session.store(), screens, main, (true, false, system_uses_light));
        let DrawnPalettes { main: palette, bar: bar_palette, glass: bar_glass, panel_glass } = drawn_palettes(&resolved.settings.look, None);
        let mut live = LiveSettings {
            config_file,
            config_file_bytes,
            session,
            paths,
            palette,
            bar_palette,
            bar_glass,
            panel_glass,
            instrument_palette: InstrumentPalette::new(instrument_palette(&resolved.settings.look)),
            system_uses_light,
            effective: resolved.settings.clone(),
            screens: screens.to_vec(),
            net: resolved.net,
            shown_reports: Vec::new(),
            watch_slot: Arc::new(Mutex::new(None)),
            watching_for: None,
            watch_restarts: WatchRestarts::default(),
            save_outcomes: Arc::new(Mutex::new(Vec::new())),
            reported_save_problems: Vec::new(),
            writer_refusal: None,
            status_net: false,
        };
        live.show_reports(resolved.colour_reports, resolved.kept_bar_device_name);
        live
    }

    /// Resolve again against `screens`, a Start hotkey held or not,
    /// returning whether the look changed.
    pub(super) fn resolve(
        &mut self,
        screens: &[KnownScreen],
        main: Option<&MainScreen>,
        hotkey_held: bool,
    ) -> bool {
        let store = self.session.store();
        let facts = (hotkey_held, self.status_net, self.system_uses_light);
        let resolved = resolve_live(&self.config_file, store, screens, main, facts);
        self.net = resolved.net;
        let look_changed = resolved.settings.look != self.effective.look;
        self.take_palettes(drawn_palettes(&resolved.settings.look, None));
        self.instrument_palette = InstrumentPalette::new(instrument_palette(&resolved.settings.look));
        self.effective = resolved.settings;
        self.screens = screens.to_vec();
        self.show_reports(resolved.colour_reports, resolved.kept_bar_device_name);
        look_changed
    }

    /// Draw with `palettes` from the next frame on.
    pub(super) fn take_palettes(&mut self, palettes: DrawnPalettes) {
        let DrawnPalettes { main, bar, glass, panel_glass } = palettes;
        (self.palette, self.bar_palette) = (main, bar);
        (self.bar_glass, self.panel_glass) = (glass, panel_glass);
    }

    /// Print each resolver line that was not printed last time.
    fn show_reports(&mut self, colour_reports: Vec<String>, kept_bar: Option<String>) {
        let mut reports = colour_reports;
        reports.extend(kept_bar.as_deref().map(kept_bar_message));
        for line in &reports {
            if !self.shown_reports.contains(line) {
                eprintln!("{line}");
            }
        }
        self.shown_reports = reports;
    }
}

/// What `store` resolves to against `screens`, with the net keeping Start
/// reachable, and the status modules while Hexway replaces the Windows
/// taskbar (`status_net`), a screen standing in for a main screen not
/// connected, and the ground `mode = system` takes (`system_uses_light`).
pub(super) fn resolve_live(
    config_file: &ConfigFile,
    store: &SettingsStore,
    screens: &[KnownScreen],
    main: Option<&MainScreen>,
    (hotkey_held, status_net, system_uses_light): (bool, bool, bool),
) -> Resolved {
    let (boxes, taskbar_edges) = screen_places(screens);
    let context = BarContext {
        main_away: main_away(screens, store.bars()),
        net: Some(NetFacts {
            screens: &boxes,
            taskbar_edges: &taskbar_edges,
            hotkey_held,
            status_net,
        }),
        system_uses_light,
    };
    let facts = screen_facts(screens, main, store.bars());
    resolve_with(store.look(), config_file, &facts, context, THEME_RULES)
}

/// What the resolver needs to know about each connected screen: its bar
/// record is the one naming the screen record it matches.
pub(super) fn screen_facts<'a>(
    screens: &'a [KnownScreen],
    main: Option<&MainScreen>,
    bars: &'a [BarRecord],
) -> Vec<ScreenFacts<'a>> {
    screens
        .iter()
        .map(|screen| ScreenFacts {
            device_name: &screen.monitor.device_name,
            is_main: main.is_some_and(|main| main.is(screen)),
            is_primary: screen.monitor.is_primary,
            bar: screen
                .record
                .as_ref()
                .and_then(|record| bars.iter().find(|bar| bar.screen == *record)),
        })
        .collect()
}
