//! What one hold of the Windows taskbar met, for the shell trace: each time
//! a look found Explorer's tray window first again with Hexway's tray
//! holding the role, by what made it look, and each taskbar window found
//! shown with no show event heard, by the look that found it. Counted from
//! the tray thread and the UI thread alike, said once at each give-back and
//! cleared there, so each hold's line counts its own. The unheard shows are
//! also counted since the app last asked, for the rule that gives a hold up,
//! and the demotions for the process's life, for the probe icon's look at
//! Hexway's tray staying first.

// -- Std Imports --
use std::sync::atomic::{AtomicU32, Ordering};

// -- Crate Imports --
use super::start_trace::{trace_start, trace_start_limited};
use crate::tray::RoleAction;

/// What made the tray look at its window's place.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum DemotionTrigger {
    /// The foreground window changed.
    Foreground,
    /// One of the two looks after a change came due.
    Recheck,
    /// Explorer changed the z-order of its windows.
    Reorder,
    /// The app asked: a layout pass, or a change it made to Explorer's
    /// taskbar.
    Layout,
}

impl DemotionTrigger {
    const ALL: [DemotionTrigger; 4] =
        [DemotionTrigger::Foreground, DemotionTrigger::Recheck, DemotionTrigger::Reorder, DemotionTrigger::Layout];

    fn name(self) -> &'static str {
        match self {
            DemotionTrigger::Foreground => "foreground",
            DemotionTrigger::Recheck => "recheck",
            DemotionTrigger::Reorder => "reorder",
            DemotionTrigger::Layout => "layout",
        }
    }
}

/// The looks that hide a taskbar window found shown, in the order the line
/// says them; a look not named here counts as the last.
const LOOKS: [&str; 6] = ["show", "layout", "bands", "repair", "tick", "other"];

static DEMOTIONS: [AtomicU32; 4] = [const { AtomicU32::new(0) }; 4];
static UNHEARD: [AtomicU32; 6] = [const { AtomicU32::new(0) }; 6];
static FRESH_UNHEARD: AtomicU32 = AtomicU32::new(0);
/// Every demotion since the process started, never cleared, so a look can
/// tell whether one came between two reads.
static EVERY_DEMOTION: AtomicU32 = AtomicU32::new(0);

/// One hold's counts, in the order of `DemotionTrigger::ALL` and `LOOKS`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
struct HoldTally {
    demotions: [u32; 4],
    unheard: [u32; 6],
}

/// Whether the hold's answer to a look, `actions`, raises Hexway's tray
/// window: it held the role and Explorer's was first.
fn is_demotion(actions: &[RoleAction]) -> bool {
    actions.contains(&RoleAction::Raise)
}

/// Count and trace a demotion when the look `trigger` made was answered with
/// `actions` that raise Hexway's tray window again.
pub(super) fn follow_demotion(actions: &[RoleAction], trigger: DemotionTrigger) {
    if !is_demotion(actions) {
        return;
    }
    DEMOTIONS[trigger as usize].fetch_add(1, Ordering::Relaxed);
    EVERY_DEMOTION.fetch_add(1, Ordering::Relaxed);
    trace_start_limited("tray demoted", || demotion_detail(trigger));
}

/// How many demotions came since the process started.
pub(in crate::platform) fn demotions_so_far() -> u32 {
    EVERY_DEMOTION.load(Ordering::Relaxed)
}

/// Count a taskbar window found shown with no show event heard by the look
/// `by`.
pub(crate) fn note_unheard_show(by: &str) {
    let index = LOOKS.iter().position(|look| *look == by).unwrap_or(LOOKS.len() - 1);
    UNHEARD[index].fetch_add(1, Ordering::Relaxed);
    FRESH_UNHEARD.fetch_add(1, Ordering::Relaxed);
}

/// The taskbar windows found shown with no show event heard since the last
/// ask, for the rule that gives the hold up; the hold's own counts stay.
pub(crate) fn take_unheard_shows() -> u32 {
    FRESH_UNHEARD.swap(0, Ordering::Relaxed)
}

/// Say the hold's counts on the trace and clear them, so the next hold
/// counts from nothing.
pub(crate) fn say_hold_tally() {
    let tally = HoldTally {
        demotions: DEMOTIONS.each_ref().map(|count| count.swap(0, Ordering::Relaxed)),
        unheard: UNHEARD.each_ref().map(|count| count.swap(0, Ordering::Relaxed)),
    };
    trace_start("hold tally", || tally_detail(&tally));
}

/// The detail of the line for a demotion `trigger` found.
fn demotion_detail(trigger: DemotionTrigger) -> String {
    format!("(trigger={})", trigger.name())
}

/// The detail of the line for a hold's counts.
fn tally_detail(tally: &HoldTally) -> String {
    let demotions: Vec<String> =
        DemotionTrigger::ALL.iter().zip(tally.demotions).map(|(trigger, count)| format!("{}={count}", trigger.name())).collect();
    let unheard: Vec<String> = LOOKS.iter().zip(tally.unheard).map(|(look, count)| format!("{look}={count}")).collect();
    format!("(demoted: {}; unheard: {})", demotions.join(" "), unheard.join(" "))
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::{DemotionTrigger, HoldTally, demotion_detail, is_demotion, tally_detail};
    use crate::tray::RoleAction;

    #[test]
    fn a_demotion_is_a_look_answered_with_a_raise() {
        assert!(is_demotion(&[RoleAction::Raise]));
        assert!(is_demotion(&[RoleAction::Raise, RoleAction::ArmRechecks]), "a foreground change's answer");
        assert!(!is_demotion(&[RoleAction::ArmRechecks]), "Hexway's tray was first");
        assert!(!is_demotion(&[RoleAction::ArmRetake(15_000)]), "Explorer restarting");
        assert!(!is_demotion(&[]));
    }

    #[test]
    fn a_demotion_names_what_made_the_tray_look() {
        assert_eq!(demotion_detail(DemotionTrigger::Foreground), "(trigger=foreground)");
        assert_eq!(demotion_detail(DemotionTrigger::Recheck), "(trigger=recheck)");
        assert_eq!(demotion_detail(DemotionTrigger::Reorder), "(trigger=reorder)");
        assert_eq!(demotion_detail(DemotionTrigger::Layout), "(trigger=layout)");
    }

    #[test]
    fn a_hold_s_counts_name_every_trigger_and_every_look_in_order() {
        let tally = HoldTally { demotions: [3, 1, 7, 0], unheard: [0, 2, 0, 0, 5, 1] };
        assert_eq!(
            tally_detail(&tally),
            concat!(
                "(demoted: foreground=3 recheck=1 reorder=7 layout=0; ",
                "unheard: show=0 layout=2 bands=0 repair=0 tick=5 other=1)"
            )
        );
        assert_eq!(
            tally_detail(&HoldTally::default()),
            "(demoted: foreground=0 recheck=0 reorder=0 layout=0; unheard: show=0 layout=0 bands=0 repair=0 tick=0 other=0)"
        );
    }
}
