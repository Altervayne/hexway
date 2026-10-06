//! The report for monitor sections in the config that match no connected
//! monitor, listing the connected device names so the right one can be copied
//! into the file.

// -- Crate Imports --
use crate::config::DockingConfiguration;
use crate::platform::Monitor;

// ##############################
// # Unmatched monitor sections #
// ##############################

/// The stderr line for monitor sections that match no connected monitor, with
/// the connected device names to copy from. `None` when every section matches.
pub(super) fn unmatched_monitor_report(
    docking: &DockingConfiguration,
    monitors: &[Monitor],
) -> Option<String> {
    let unmatched: Vec<String> = docking
        .device_names()
        .filter(|name| {
            !monitors
                .iter()
                .any(|monitor| monitor.device_name.eq_ignore_ascii_case(name))
        })
        .map(|name| format!("[{name}]"))
        .collect();
    if unmatched.is_empty() {
        return None;
    }
    let connected: Vec<&str> = monitors
        .iter()
        .map(|monitor| monitor.device_name.as_str())
        .collect();
    let (noun, verb) = if unmatched.len() == 1 {
        ("section", "matches")
    } else {
        ("sections", "match")
    };
    Some(format!(
        "hexway: config.ini {noun} {} {verb} no connected monitor (connected: {})",
        unmatched.join(", "),
        connected.join(", ")
    ))
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::unmatched_monitor_report;
    use crate::config::{DockEdge, DockingConfiguration, MonitorDockingPreference};
    use crate::platform::{Monitor, ScreenRectangle};

    const FIRST: &str = r"\\.\DISPLAY1";
    const SECOND: &str = r"\\.\DISPLAY2";
    const THIRD: &str = r"\\.\DISPLAY3";

    fn monitor(device_name: &str) -> Monitor {
        let bounds = ScreenRectangle {
            left: 0,
            top: 0,
            right: 1920,
            bottom: 1080,
        };
        Monitor {
            device_name: device_name.to_owned(),
            bounds,
            work_area: bounds,
            is_primary: false,
            dpi: 96,
        }
    }

    fn docking_with(device_names: &[&str]) -> DockingConfiguration {
        let mut docking = DockingConfiguration::new();
        for device_name in device_names {
            docking.set_preference(MonitorDockingPreference::new(
                (*device_name).to_owned(),
                DockEdge::Top,
                true,
            ));
        }
        docking
    }

    #[test]
    fn matching_sections_report_nothing() {
        let monitors = [monitor(FIRST)];
        let docking = docking_with(&[r"\\.\display1"]);
        assert_eq!(unmatched_monitor_report(&docking, &monitors), None);
    }

    #[test]
    fn an_unmatched_section_lists_the_connected_monitors() {
        let monitors = [monitor(FIRST), monitor(SECOND)];
        let docking = docking_with(&[THIRD]);
        assert_eq!(
            unmatched_monitor_report(&docking, &monitors).as_deref(),
            Some(concat!(
                r"hexway: config.ini section [\\.\DISPLAY3] matches no connected monitor ",
                r"(connected: \\.\DISPLAY1, \\.\DISPLAY2)"
            ))
        );
    }

    #[test]
    fn several_unmatched_sections_share_one_line() {
        let monitors = [monitor(FIRST)];
        let docking = docking_with(&[SECOND, THIRD]);
        let report = unmatched_monitor_report(&docking, &monitors).unwrap_or_default();
        assert!(report.contains(r"sections [\\.\DISPLAY2], [\\.\DISPLAY3] match"));
        assert_eq!(report.lines().count(), 1);
    }
}
