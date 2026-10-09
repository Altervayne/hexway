//! The settings the app runs on, kept live: the last good `config.ini`, the
//! `settings.ini` session, and what they resolve to against the connected
//! screens, with the palette drawn from it. The renderer's accent guard is
//! injected into the resolver here, so `config` never names a render type.

// -- Std Imports --
use std::sync::{Arc, Mutex};

// -- Crate Imports --
use super::watch_restart::WatchRestarts;
use crate::app::settings_watch::WatchSlot;
use crate::app::request_worker::OutcomeQueue;
use crate::config::{
    AccentRefusal, AccentSeed, ConfigFile, CuratedAccent, EffectiveSettings, SaveOutcome,
    SaveRefused, ScreenFacts, SettingsPaths, SettingsSession, kept_bar_message, resolve,
};
use crate::platform::{Monitor, WatchedChanges};
use crate::render::theme::{
    AccentChoice, AccentPreset, AccentRefusalKind, Palette, Rgb8, ThemeChoice, accent_verdict,
};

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
    pub(super) palette: Palette,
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
    /// The resolver lines last printed, so a line is printed when it appears,
    /// not on every resolve.
    shown_reports: Vec<String>,
}

impl LiveSettings {
    pub(super) fn new(
        startup: StartupSettings,
        monitors: &[Monitor],
        default_bar_monitor: Option<&str>,
    ) -> LiveSettings {
        let StartupSettings {
            config_file,
            config_file_bytes,
            session,
            paths,
        } = startup;
        let resolved = resolve(
            session.store().look(),
            &config_file,
            &screen_facts(monitors, default_bar_monitor),
            accent_guard,
        );
        let mut live = LiveSettings {
            config_file,
            config_file_bytes,
            session,
            paths,
            palette: palette_for(resolved.settings.look.accent),
            effective: resolved.settings.clone(),
            shown_reports: Vec::new(),
            watch_slot: Arc::new(Mutex::new(None)),
            watching_for: None,
            watch_restarts: WatchRestarts::default(),
            save_outcomes: Arc::new(Mutex::new(Vec::new())),
            reported_save_problems: Vec::new(),
            writer_refusal: None,
        };
        live.show_reports(resolved.accent_reports, resolved.kept_bar_device_name);
        live
    }

    /// Resolve again against `monitors`, returning whether the look changed.
    pub(super) fn resolve(
        &mut self,
        monitors: &[Monitor],
        default_bar_monitor: Option<&str>,
    ) -> bool {
        let resolved = resolve(
            self.session.store().look(),
            &self.config_file,
            &screen_facts(monitors, default_bar_monitor),
            accent_guard,
        );
        let look_changed = resolved.settings.look != self.effective.look;
        self.palette = palette_for(resolved.settings.look.accent);
        self.effective = resolved.settings;
        self.show_reports(resolved.accent_reports, resolved.kept_bar_device_name);
        look_changed
    }

    /// Print each resolver line that was not printed last time.
    fn show_reports(&mut self, accent_reports: Vec<String>, kept_bar: Option<String>) {
        let mut reports = accent_reports;
        reports.extend(kept_bar.as_deref().map(kept_bar_message));
        for line in &reports {
            if !self.shown_reports.contains(line) {
                eprintln!("{line}");
            }
        }
        self.shown_reports = reports;
    }
}

/// What the resolver needs to know about each connected screen.
fn screen_facts<'a>(
    monitors: &'a [Monitor],
    default_bar_monitor: Option<&str>,
) -> Vec<ScreenFacts<'a>> {
    monitors
        .iter()
        .map(|monitor| ScreenFacts {
            device_name: &monitor.device_name,
            is_main: default_bar_monitor
                .is_some_and(|name| name.eq_ignore_ascii_case(&monitor.device_name)),
            is_primary: monitor.is_primary,
        })
        .collect()
}

// ##########
// # Accent #
// ##########

/// The palette an accent seed resolves to.
fn palette_for(accent: AccentSeed) -> Palette {
    let accent = match accent {
        AccentSeed::Curated(curated) => AccentChoice::Preset(match curated {
            CuratedAccent::Corridor => AccentPreset::Corridor,
            CuratedAccent::Signal => AccentPreset::Signal,
            CuratedAccent::Ion => AccentPreset::Ion,
            CuratedAccent::Verdant => AccentPreset::Verdant,
            CuratedAccent::Nebula => AccentPreset::Nebula,
            CuratedAccent::Mono => AccentPreset::Mono,
        }),
        AccentSeed::Custom { red, green, blue } => {
            AccentChoice::Custom(Rgb8::new(red, green, blue))
        }
    };
    Palette::resolve(&ThemeChoice { accent }).0
}

/// The renderer's verdict on a custom accent, in the resolver's terms.
fn accent_guard(red: u8, green: u8, blue: u8) -> Result<(), AccentRefusal> {
    accent_verdict(Rgb8::new(red, green, blue)).map_err(|refusal| match refusal {
        AccentRefusalKind::TooDark => AccentRefusal::TooDark,
        AccentRefusalKind::NoReadableText => AccentRefusal::NoReadableText,
        AccentRefusalKind::TooCloseToAlert => AccentRefusal::TooCloseToAlert,
    })
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::{accent_guard, palette_for};
    use crate::config::{AccentRefusal, AccentSeed, CuratedAccent};
    use crate::render::theme::Palette;

    #[test]
    fn the_corridor_accent_resolves_to_the_brand_palette() {
        assert_eq!(
            palette_for(AccentSeed::Curated(CuratedAccent::Corridor)),
            Palette::CORRIDOR
        );
    }

    #[test]
    fn the_guard_passes_a_readable_accent_and_names_why_it_refuses_one() {
        assert_eq!(accent_guard(0x3C, 0xC4, 0xD8), Ok(()));
        assert_eq!(accent_guard(0x20, 0x20, 0x20), Err(AccentRefusal::TooDark));
        assert_eq!(
            accent_guard(0xE0, 0x53, 0x3B),
            Err(AccentRefusal::TooCloseToAlert)
        );
    }
}
