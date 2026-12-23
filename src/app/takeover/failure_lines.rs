//! The shell trace's details for each way a hold of the Windows taskbar
//! fails or ends: a refused take (with the touch whose self-check refused
//! it), a record settled and who settled it, a
//! give-back, Explorer's sustained fight, the re-hide after Explorer
//! restarts, and a guardian lost. Each is a run of `key=value` tokens a
//! tester's log is searched by. Pure; the app hands each to the trace, which
//! asks for it only while it is on. No detail names a window title or a
//! path.

// -- Crate Imports --
use super::recovery::Settled;
use super::way_back::{GiveBack, TakeRefusal, WayBack};

/// Who settles a record, as the trace names them.
pub(in crate::app) const BY_START: &str = "start";
pub(in crate::app) const BY_TAKE: &str = "take";
pub(in crate::app) const BY_RESTORE_COMMAND: &str = "restore_command";
pub(in crate::app) const BY_SETUP: &str = "setup";
pub(in crate::app) const BY_UNINSTALL: &str = "uninstall";
pub(in crate::app) const BY_GUARDIAN: &str = "guardian";
pub(in crate::app) const BY_GIVE_BACK: &str = "give_back";

fn yes_no(value: bool) -> &'static str {
    if value { "yes" } else { "no" }
}

/// The detail of the line for a take refused as `refusal`, after it gave
/// back what it changed.
pub(in crate::app) fn refusal_detail(refusal: TakeRefusal) -> String {
    match (refusal, refusal.touch()) {
        (TakeRefusal::WindowsChanged(_), Some(touch)) => format!("(refusal=WindowsChanged touch={})", touch.name()),
        (_, Some(touch)) => format!("(refusal={refusal:?} touch={})", touch.name()),
        (_, None) => format!("(refusal={refusal:?})"),
    }
}

/// A way back as its token, and a failed self-check's touch as one more.
fn way_token(way: WayBack) -> String {
    let named = format!("{way:?}");
    match way {
        WayBack::WindowsChanged(touch) => format!("{} touch={}", named.split('(').next().unwrap_or_default(), touch.name()),
        _ => named,
    }
}

/// The detail of the line for a take refused before it began: the record
/// settled as `settled` does not allow one.
pub(in crate::app) fn unsettled_detail(settled: Settled) -> String {
    format!("(refusal=Unsettled settled={})", settled_token(settled))
}

/// The detail of the line for a settle or a take `by` names, refused
/// because another one holds the settle lock.
pub(in crate::app) fn lock_held_detail(by: &str) -> String {
    format!("(lock=held by={by})")
}

/// The detail of the line for a record settled as `settled` by `by`.
pub(in crate::app) fn settled_detail(settled: Settled, by: &str) -> String {
    format!("(settled={} by={by})", settled_token(settled))
}

fn settled_token(settled: Settled) -> &'static str {
    match settled {
        Settled::Nothing => "nothing",
        Settled::Restored { checked: true } => "restored_checked",
        Settled::Restored { checked: false } => "restored_unchecked",
        Settled::HolderRuns => "holder_runs",
        Settled::ShownOnly => "shown_only",
        Settled::Foreign => "foreign_set_aside",
        Settled::LockHeld => "lock_held",
    }
}

/// The detail of the line for a give-back as `way` that went as `back`;
/// `by_guard` when the restore guard gave the hold back before the app
/// followed.
pub(in crate::app) fn give_back_detail(way: WayBack, back: GiveBack, by_guard: bool) -> String {
    let way = way_token(way);
    if by_guard {
        return format!("(way={way} by=restore_guard)");
    }
    format!("(way={way} put_back={} recorded={})", yes_no(back.put_back), yes_no(back.recorded))
}

/// The detail of the line for Explorer's sustained fight, which gives the
/// taskbar back after the hold stood `held_secs` seconds.
pub(in crate::app) fn fight_detail(held_secs: i64) -> String {
    format!("(held_secs={})", held_secs.max(0))
}

/// The detail of the line for a guardian that ended while the hold stands:
/// whether a new one was `started` in its place, and whether it is the
/// `second` lost in this hold, which no new one follows.
pub(in crate::app) fn guardian_lost_detail(started: bool, second: bool) -> String {
    format!("(restarted={} second={})", yes_no(started), yes_no(second))
}

/// The detail of the line for the re-hide after Explorer restarted:
/// whether its taskbar now belongs to a `new_process`, and whether that
/// process's shows are `heard`.
pub(in crate::app) fn restart_detail(new_process: bool, heard: bool) -> String {
    format!("(new_explorer={} shows_heard={})", yes_no(new_process), yes_no(heard))
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::{
        fight_detail, give_back_detail, guardian_lost_detail, lock_held_detail, refusal_detail, restart_detail, settled_detail,
        unsettled_detail,
    };
    use crate::app::takeover::recovery::Settled;
    use crate::app::takeover::touch_check::ShellTouch;
    use crate::app::takeover::way_back::{GiveBack, TakeRefusal, WayBack};

    #[test]
    fn a_refused_take_names_its_refusal() {
        assert_eq!(refusal_detail(TakeRefusal::StateNotApplied), "(refusal=StateNotApplied touch=auto_hide)");
        assert_eq!(refusal_detail(TakeRefusal::NotHidden), "(refusal=NotHidden touch=hide_windows)");
        assert_eq!(refusal_detail(TakeRefusal::NoGuardian), "(refusal=NoGuardian)");
        assert_eq!(
            refusal_detail(TakeRefusal::WindowsChanged(ShellTouch::AppbarCopy)),
            "(refusal=WindowsChanged touch=appbar_copy)"
        );
        let changed = GiveBack { put_back: true, recorded: true };
        assert_eq!(
            give_back_detail(WayBack::WindowsChanged(ShellTouch::ShowEvents), changed, false),
            "(way=WindowsChanged touch=show_events put_back=yes recorded=yes)"
        );
        assert_eq!(unsettled_detail(Settled::HolderRuns), "(refusal=Unsettled settled=holder_runs)");
        assert_eq!(lock_held_detail("take"), "(lock=held by=take)");
    }

    #[test]
    fn a_settle_says_what_it_did_and_who_settled() {
        assert_eq!(settled_detail(Settled::Restored { checked: true }, "start"), "(settled=restored_checked by=start)");
        assert_eq!(
            settled_detail(Settled::Restored { checked: false }, "restore_command"),
            "(settled=restored_unchecked by=restore_command)"
        );
        assert_eq!(settled_detail(Settled::Nothing, "take"), "(settled=nothing by=take)");
        assert_eq!(settled_detail(Settled::ShownOnly, "setup"), "(settled=shown_only by=setup)");
        assert_eq!(settled_detail(Settled::Foreign, "uninstall"), "(settled=foreign_set_aside by=uninstall)");
    }

    #[test]
    fn a_give_back_names_its_way_and_whether_it_was_put_back_and_recorded() {
        let clean = GiveBack { put_back: true, recorded: true };
        assert_eq!(give_back_detail(WayBack::Quit, clean, false), "(way=Quit put_back=yes recorded=yes)");
        let unchecked = GiveBack { put_back: false, recorded: false };
        assert_eq!(give_back_detail(WayBack::ShownAgain, unchecked, false), "(way=ShownAgain put_back=no recorded=no)");
        assert_eq!(give_back_detail(WayBack::Panic, clean, true), "(way=Panic by=restore_guard)");
    }

    #[test]
    fn a_fight_and_a_restart_say_what_the_hold_met() {
        assert_eq!(fight_detail(312), "(held_secs=312)");
        assert_eq!(fight_detail(-4), "(held_secs=0)", "a clock set back");
        assert_eq!(restart_detail(true, true), "(new_explorer=yes shows_heard=yes)");
        assert_eq!(restart_detail(false, false), "(new_explorer=no shows_heard=no)");
    }

    #[test]
    fn a_lost_guardian_says_whether_another_took_its_place() {
        assert_eq!(guardian_lost_detail(true, false), "(restarted=yes second=no)");
        assert_eq!(guardian_lost_detail(false, false), "(restarted=no second=no)");
        assert_eq!(guardian_lost_detail(false, true), "(restarted=no second=yes)");
        assert_eq!(settled_detail(Settled::Restored { checked: true }, super::BY_GUARDIAN), "(settled=restored_checked by=guardian)");
    }
}
