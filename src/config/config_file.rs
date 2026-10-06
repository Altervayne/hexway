//! What `config.ini` says: the look and per-screen bar keys as optional
//! layers over `settings.ini` and the presets, the launchers, and the sampling
//! cadence. Every field carries a default, so a missing, empty, or partial file
//! still yields a running app. Stays a leaf: no windows-rs, no `unsafe`, and it
//! names no `ui`/`app`/`render` type.

// -- Std Imports --
use std::time::Duration;

// -- Crate Imports --
use super::docking::DockEdge;
use super::look::{BarForm, BarWidth, LookLayer};

// ###############
// # Config file #
// ###############

/// Everything `config.ini` says. The look keys and the per-screen bar keys are
/// layers: each one it sets overrides `settings.ini` and the presets, and each
/// one it leaves unset falls through to them.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct ConfigFile {
    pub look: LookLayer,
    /// The monitor sections, in file order, at most one per screen (the first
    /// of two sections naming the same screen wins).
    pub screens: Vec<ScreenSection>,
    pub launcher: LauncherConfig,
    pub monitoring: MonitoringConfig,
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
        }
    }
}

// ###################
// # Launcher config #
// ###################

/// One launcher entry: the label a row shows and the application it opens. Owned
/// strings, so a configured target lives as long as the config and the launch
/// action can consume it after the widget borrow ends.
#[derive(Clone, Debug, PartialEq)]
pub struct LauncherEntry {
    pub label: String,
    pub target: String,
}

impl LauncherEntry {
    /// The label of the default launcher entry.
    pub const DEFAULT_LABEL: &str = "Files";

    /// The application the default launcher entry opens.
    pub const DEFAULT_TARGET: &str = "explorer.exe";
}

impl Default for LauncherEntry {
    fn default() -> Self {
        LauncherEntry {
            label: Self::DEFAULT_LABEL.to_owned(),
            target: Self::DEFAULT_TARGET.to_owned(),
        }
    }
}

/// The configured launcher entries, in display order. A config that names no
/// launcher section yields the single default entry; a config that names launcher
/// sections but leaves them all without a target yields an empty list, since the
/// user deliberately opted out of the default rather than silently getting it
/// back.
#[derive(Clone, Debug, PartialEq)]
pub struct LauncherConfig {
    pub entries: Vec<LauncherEntry>,
}

impl Default for LauncherConfig {
    fn default() -> Self {
        LauncherConfig {
            entries: vec![LauncherEntry::default()],
        }
    }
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
