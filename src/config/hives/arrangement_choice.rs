//! Which arrangement a hive click uses, chosen from the screens connected
//! now and never written, and the rule that a second arrangement for the
//! same screens is set aside.

// -- Crate Imports --
use super::arrangement::HiveArrangement;
use crate::config::start::{StartProblem, StartRecordSink};

/// The arrangement a click uses on the screens connected now, `connected`
/// by screen record id: the one saved for exactly these screens, else the
/// one placing the most members on connected screens, ties going to more
/// screens in its setup, then the later save, then file order. `None` when
/// the hive has no usable arrangement.
pub fn choose_arrangement<'hive>(
    arrangements: &'hive [HiveArrangement],
    connected: &[String],
) -> Option<&'hive HiveArrangement> {
    let usable: Vec<&HiveArrangement> = arrangements
        .iter()
        .filter(|arrangement| arrangement.usable)
        .collect();
    let mut sorted_connected: Vec<String> = connected.to_vec();
    sorted_connected.sort();
    sorted_connected.dedup();
    if let Some(exact) = usable
        .iter()
        .find(|arrangement| arrangement.setup == sorted_connected)
    {
        return Some(exact);
    }
    let placed_here = |arrangement: &HiveArrangement| {
        arrangement
            .placements
            .iter()
            .filter(|placement| sorted_connected.contains(&placement.screen))
            .count()
    };
    let mut best: Option<&HiveArrangement> = None;
    for arrangement in usable {
        let better = match best {
            None => true,
            Some(kept) => {
                let ours = (
                    placed_here(arrangement),
                    arrangement.setup.len(),
                    arrangement.saved.as_deref().unwrap_or(""),
                );
                let theirs = (
                    placed_here(kept),
                    kept.setup.len(),
                    kept.saved.as_deref().unwrap_or(""),
                );
                ours > theirs
            }
        };
        if better {
            best = Some(arrangement);
        }
    }
    best
}

/// Mark every arrangement after the first for the same screens as not used,
/// reporting each.
pub(in crate::config) fn set_aside_repeats(
    arrangements: &mut [HiveArrangement],
    lines: &[(usize, String)],
    sink: &mut StartRecordSink<'_>,
) {
    for index in 0..arrangements.len() {
        if !arrangements[index].usable {
            continue;
        }
        let repeat = arrangements[..index]
            .iter()
            .any(|earlier| earlier.usable && earlier.setup == arrangements[index].setup);
        if repeat {
            arrangements[index].usable = false;
            if let Some((line, name)) = lines.get(index) {
                sink.problem_at(*line, name, StartProblem::SameScreensAsEarlier);
            }
        }
    }
}
