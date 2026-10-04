//! The persisted application model: the plain data loaded once at startup and
//! mapped into the app, ui, and render layers at construction. Every field
//! carries a default so a missing, empty, or partial file still yields a running
//! app; the defaults reproduce the values that were hardcoded before the config
//! existed, so behaviour with no file on disk is unchanged. Stays a leaf — no
//! windows-rs, no `unsafe`, and it names no `ui`/`app`/`render` type.

// -- Std Imports --
use std::time::Duration;

// -- Crate Imports --
use super::docking::DockingConfiguration;

// ##############
// # App config #
// ##############

/// The whole persisted model. Plain data, assembled field by field from the file
/// (or from `Default` when the file is absent or a field is missing). The docking
/// preferences are the marquee value; the rest reproduce former constants.
#[derive(Clone, Debug, PartialEq)]
pub struct AppConfig {
    pub bar: BarConfig,
    pub docking: DockingConfiguration,
    pub launcher: LauncherConfig,
    pub monitoring: MonitoringConfig,
}

impl Default for AppConfig {
    fn default() -> Self {
        AppConfig {
            bar: BarConfig::default(),
            // Empty, not per-monitor-populated: the effective per-monitor default
            // is derived against the live monitor list at construction (bottom
            // edge, enabled iff primary), so the stored fallback is simply "no
            // preferences" and the derivation owns the policy.
            docking: DockingConfiguration::new(),
            launcher: LauncherConfig::default(),
            monitoring: MonitoringConfig::default(),
        }
    }
}

// ##############
// # Bar config #
// ##############

/// The bar's own settings. Only its thickness is user-editable today.
#[derive(Clone, Debug, PartialEq)]
pub struct BarConfig {
    /// The bar's cross-axis thickness in logical pixels (DIPs), scaled to
    /// physical pixels per monitor at draw time so it keeps its apparent size at
    /// any display scale.
    pub thickness_logical_pixels: f32,
}

impl BarConfig {
    /// The thickness the bar shipped with before it was configurable, and the
    /// value a missing or unreadable `thickness_logical_pixels` falls back to.
    pub const DEFAULT_THICKNESS_LOGICAL_PIXELS: f32 = 48.0;

    /// The thickness range a configured value is clamped into. A bar thinner than
    /// the floor cannot show its labels and one past the ceiling would swallow the
    /// desktop; clamping keeps a fat-fingered number harmless rather than letting
    /// it deform the screen reservation.
    pub const MINIMUM_THICKNESS_LOGICAL_PIXELS: f32 = 16.0;
    pub const MAXIMUM_THICKNESS_LOGICAL_PIXELS: f32 = 256.0;
}

impl Default for BarConfig {
    fn default() -> Self {
        BarConfig {
            thickness_logical_pixels: Self::DEFAULT_THICKNESS_LOGICAL_PIXELS,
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
    /// The label the launcher shipped with before it was configurable.
    pub const DEFAULT_LABEL: &str = "Files";

    /// The application the launcher shipped opening before it was configurable.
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
/// launcher section yields the single default entry, so behaviour with no
/// launcher config is unchanged from before the list existed; a config that names
/// launcher sections but leaves them all without a target yields an empty list —
/// the user deliberately opted out of the default rather than silently getting it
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
    /// number of milliseconds — a scalar a human can edit without unit syntax —
    /// and held here as a `Duration`.
    pub sample_interval: Duration,
}

impl MonitoringConfig {
    /// The cadence the metrics worker shipped with before it was configurable, and
    /// the value a missing or unreadable `sample_interval` falls back to.
    pub const DEFAULT_SAMPLE_INTERVAL_MILLISECONDS: u64 = 1_000;

    /// The cadence range a configured value is clamped into. A zero (or near-zero)
    /// interval would spin the worker thread with no idle wait — the opposite of
    /// the project's low-idle-CPU goal — so the floor keeps a mistaken `0` from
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
