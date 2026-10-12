//! Repeat rules: reading an `RRULE` into the subset Hexway expands, the dates
//! each period of it holds, and stepping it across a range under the caps.

// Submodules.
mod expand;
mod periods;
#[cfg(test)]
mod recurrence_tests;
mod rule;

pub use expand::{Expanded, WallRange, expand_rule};
#[cfg(test)]
pub use rule::RecurrenceRule;
pub use rule::{RuleEnd, parse_rule};
