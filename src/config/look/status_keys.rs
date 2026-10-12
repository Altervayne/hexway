//! The keys of the bar's status: `[clock] seconds`, whether the clock shows
//! them, with the world clocks of the same section, and `[monitoring]
//! sample_interval`, how often the system status is read. Both files read them
//! through here. The interval is clamped as it is read, away from a busy-spin
//! floor, and the clamp is reported.

// -- Crate Imports --
use super::look_keys::{LayerSource, LookLayer};
use crate::config::config_file::MonitoringConfig;
use crate::config::diagnostic::Diagnostic;
use crate::config::ini::IniSection;
use crate::config::status::{WORLD_CLOCK_KEYS, read_world_clocks};
use crate::config::values::{
    clamp_reported, parse_bool, parse_milliseconds, read_value, report_unknown_keys,
};

pub(in crate::config) const SECTION_CLOCK: &str = "clock";
pub(in crate::config) const KEY_SECONDS: &str = "seconds";
pub(in crate::config) const SECTION_MONITORING: &str = "monitoring";
pub(in crate::config) const KEY_SAMPLE_INTERVAL: &str = "sample_interval";

/// Read the `[clock]` section into a layer.
pub(in crate::config) fn read_clock_section(
    section: &IniSection,
    source: LayerSource,
    layer: &mut LookLayer,
    diagnostics: &mut Vec<Diagnostic>,
) {
    let mut keys = vec![KEY_SECONDS];
    keys.extend(WORLD_CLOCK_KEYS);
    report_unknown_keys(section, &keys, diagnostics);
    read_world_clocks(section, &mut layer.world_clocks, diagnostics);
    let fallback = match source {
        LayerSource::ConfigFile => "settings.ini or off",
        LayerSource::SettingsFile => "off",
    };
    layer.clock_seconds = read_value(section, KEY_SECONDS, parse_bool, fallback, diagnostics)
        .map(|(seconds, _)| seconds);
}

/// Read the `[monitoring]` section into a layer: the interval in whole
/// milliseconds, clamped into its range.
pub(in crate::config) fn read_monitoring_section(
    section: &IniSection,
    source: LayerSource,
    layer: &mut LookLayer,
    diagnostics: &mut Vec<Diagnostic>,
) {
    report_unknown_keys(section, &[KEY_SAMPLE_INTERVAL], diagnostics);
    let default = MonitoringConfig::DEFAULT_SAMPLE_INTERVAL_MILLISECONDS;
    let fallback = match source {
        LayerSource::ConfigFile => format!("settings.ini or {default}"),
        LayerSource::SettingsFile => default.to_string(),
    };
    layer.sample_interval = read_value(
        section,
        KEY_SAMPLE_INTERVAL,
        parse_milliseconds,
        fallback,
        diagnostics,
    )
    .map(|(value, entry)| {
        clamp_reported(
            section,
            entry,
            value,
            MonitoringConfig::MINIMUM_SAMPLE_INTERVAL_MILLISECONDS,
            MonitoringConfig::MAXIMUM_SAMPLE_INTERVAL_MILLISECONDS,
            diagnostics,
        )
    });
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use crate::config::store_from_text;

    #[test]
    fn settings_ini_holds_the_clock_and_the_sample_interval() {
        let store = store_from_text("[clock]\nseconds = yes\n[Monitoring]\nsample_interval = 50\n");
        assert_eq!(store.look().clock_seconds, Some(true));
        assert_eq!(store.look().sample_interval, Some(100));
        let unset = store_from_text("[monitoring]\nsample_interval = soon\n");
        assert_eq!(unset.look().sample_interval, None);
    }
}
