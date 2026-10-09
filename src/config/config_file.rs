//! What `config.ini` says: the look and per-screen bar keys as optional
//! layers over `settings.ini` and the presets, the launchers, and the sampling
//! cadence. Every field carries a default, so a missing, empty, or partial file
//! still yields a running app. Stays a leaf: no windows-rs, no `unsafe`, and it
//! names no `ui`/`app`/`render` type.

// -- Std Imports --
use std::time::Duration;

// -- Crate Imports --
use super::docking::DockEdge;
use super::lock_lines::LockLine;
use super::look::{BarForm, BarWidth, LookLayer};
use super::windows::WindowScope;

// ###############
// # Config file #
// ###############

/// Everything `config.ini` says. The look keys (the sampling cadence among
/// them) and the per-screen bar keys are layers: each one it sets overrides `settings.ini` and the presets, and each
/// one it leaves unset falls through to them.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct ConfigFile {
    pub look: LookLayer,
    /// The monitor sections, in file order, at most one per screen (the first
    /// of two sections naming the same screen wins).
    pub screens: Vec<ScreenSection>,
    pub launcher: LauncherConfig,
    /// The line behind each key it locks.
    pub locks: Vec<LockLine>,
    /// The line behind each bar key a monitor section locks on its screen.
    pub screen_locks: Vec<LockLine>,
}

impl ConfigFile {
    /// The monitor section for a screen, matched ignoring ASCII case, so
    /// `\\.\display1` is the screen the platform reports as `\\.\DISPLAY1`.
    pub fn screen_section(&self, device_name: &str) -> Option<&ScreenSection> {
        self.screens
            .iter()
            .find(|section| section.device_name.eq_ignore_ascii_case(device_name))
    }
}

/// One monitor section: the bar keys for the screen it names. Every key is
/// optional; the resolver fills each one the section leaves out.
#[derive(Clone, Debug, PartialEq)]
pub struct ScreenSection {
    /// The device name as the person wrote it.
    pub device_name: String,
    pub edge: Option<DockEdge>,
    pub enabled: Option<bool>,
    pub form: Option<BarForm>,
    pub thickness_logical_pixels: Option<f32>,
    pub width: Option<BarWidth>,
    /// Which windows this screen's bar lists, over `[window_list] scope`.
    pub window_scope: Option<WindowScope>,
}

impl ScreenSection {
    pub fn new(device_name: String) -> ScreenSection {
        ScreenSection {
            device_name,
            edge: None,
            enabled: None,
            form: None,
            thickness_logical_pixels: None,
            width: None,
            window_scope: None,
        }
    }
}

// ###################
// # Launcher config #
// ###################

/// One launcher entry: the section it came from, which is its identity (a Start
/// tile names it as `config:<section>`), the label its tile shows, and what it
/// opens.
#[derive(Clone, Debug, PartialEq)]
pub struct LauncherEntry {
    /// The section name as written: `launcher.Terminal`, or `launcher`.
    pub section_name: String,
    /// Its own label, or empty for a bare `[launcher]` with none: its tile
    /// shows the name Hexway words for Files.
    pub label: String,
    pub target: String,
}

impl LauncherEntry {
    /// What a bare `[launcher]` with no target opens.
    pub const DEFAULT_TARGET: &str = "explorer.exe";
}

/// The configured launcher entries, in file order. Each becomes a locked Start
/// tile; a file with no launcher section has none.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct LauncherConfig {
    pub entries: Vec<LauncherEntry>,
}

// #####################
// # Monitoring config #
// #####################

/// The system-metrics settings. Only the sampling cadence is user-editable today.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct MonitoringConfig {
    /// How often the metrics worker samples and posts. Stored on disk as a whole
    /// number of milliseconds (a scalar a human can edit without unit syntax)
    /// and held here as a `Duration`.
    pub sample_interval: Duration,
}

impl MonitoringConfig {
    /// The default cadence: the value a missing or unreadable `sample_interval`
    /// falls back to.
    pub const DEFAULT_SAMPLE_INTERVAL_MILLISECONDS: u64 = 1_000;

    /// The cadence range a configured value is clamped into. A zero (or near-zero)
    /// interval would spin the worker thread with no idle wait, the opposite of
    /// the project's low-idle-CPU goal, so the floor keeps a mistaken `0` from
    /// pegging a core; the ceiling caps a runaway value at a still-updating hour.
    pub const MINIMUM_SAMPLE_INTERVAL_MILLISECONDS: u64 = 100;
    pub const MAXIMUM_SAMPLE_INTERVAL_MILLISECONDS: u64 = 3_600_000;
}

impl Default for MonitoringConfig {
    fn default() -> Self {
        MonitoringConfig {
            sample_interval: Duration::from_millis(Self::DEFAULT_SAMPLE_INTERVAL_MILLISECONDS),
        }
    }
}
