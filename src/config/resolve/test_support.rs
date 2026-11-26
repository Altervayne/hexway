//! Test-only resolver entry points, re-exported by the parent so tests reach
//! them at the paths the resolver's own items use.

// -- Crate Imports --
use super::super::config_file::ConfigFile;
use super::super::look::LookLayer;
use super::{BarContext, Resolved, ScreenFacts, ThemeRules, resolve_with};

pub use super::accent::RefusedAccent;

/// Resolve the effective settings for `screens`, knowing nothing beyond
/// them and with no net.
pub fn resolve(
    settings_look: &LookLayer,
    config_file: &ConfigFile,
    screens: &[ScreenFacts],
    rules: ThemeRules,
) -> Resolved {
    resolve_with(settings_look, config_file, screens, BarContext::default(), rules)
}
