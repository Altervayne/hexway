//! Quiet mode and Focus, pure: Hexway's own calm, never Windows' Do not
//! disturb. Quiet mode runs for a chosen time or until the person turns it
//! off, and by itself while the person presents when the setting asks; Focus
//! is a timer of 25, 50 or 90 minutes. Both are kept as absolute instants,
//! so a restart or a sleep finds them where the clock says, bounded so a
//! clock that jumped or a hand edit cannot hold the bar quiet for a week.
//! What either holds back is delivered when it ends; a line about safety is
//! never held.

// Submodules.
mod held_lines;
mod quiet_choice;
mod quiet_state;
#[cfg(test)]
mod quiet_tests;

pub(in crate::app) use held_lines::{HeldLines, LineKind};
pub(in crate::app) use quiet_choice::{QuietChoice, TOMORROW_HOUR, tomorrow_at};
pub(in crate::app) use quiet_state::{Calm, QuietState, minutes_left};
#[cfg(test)]
pub(in crate::app) use quiet_state::minutes_run;
