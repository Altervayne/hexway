//! A step's soft keys: `on_failure` and `timeout_ms`. A bad value here falls
//! back and is reported without touching the routine, since these keys decide
//! how a failure is handled and how long to wait, never what runs. The window
//! keys are read in `step_window`.

// -- Crate Imports --
use super::StartRecordSink;
use crate::config::ini::IniSection;
use crate::config::values::read_value;

/// The keys whose bad value falls back without touching the routine.
pub(super) fn check_soft_keys(section: &IniSection, sink: &mut StartRecordSink<'_>) {
    let diagnostics = &mut *sink.diagnostics;
    read_value(
        section,
        "on_failure",
        |value: &str| {
            ["ask", "skip", "stop"]
                .iter()
                .any(|token| value.eq_ignore_ascii_case(token))
                .then_some(())
                .ok_or("ask, skip, or stop")
        },
        "ask",
        diagnostics,
    );
    if let Some((timeout, entry)) = read_value(
        section,
        "timeout_ms",
        |value| {
            value
                .parse::<u32>()
                .map_err(|_| "a whole number of milliseconds")
        },
        "the default",
        diagnostics,
    ) {
        crate::config::values::clamp_reported(section, entry, timeout, 5_000, 120_000, diagnostics);
    }
}
