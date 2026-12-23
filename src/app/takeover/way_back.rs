//! Taking the Windows taskbar's place and giving it back, as steps in their
//! order, asked of whoever holds the hands: the app while it runs, the
//! restore guard when it ends by a panic or with the session, a start or the
//! restore command when a hold was never given back. The order is the
//! safety. A take has a guardian process watch Hexway first, and records how
//! Windows was before it changes anything; with no guardian or no record
//! nothing changes, so whatever ends Hexway afterwards, the guardian or its
//! next start can put the taskbar back. It then listens for Explorer showing
//! the taskbar before it sets auto-hide, since setting it, hiding and
//! settling the bands each make Explorer lay out and show its taskbars again;
//! a show heard meanwhile waits until the hold stands, and a refused take
//! stops listening. Once auto-hide is set it waits, bounded, for Explorer to
//! release its taskbar's strips before it hides them, since a taskbar window
//! hidden first can keep its strip. A take stands only on what reads back:
//! auto-hide as set before the hide, and the main window hidden after it,
//! within a bounded wait; else it gives back. Its bars settle their bands once the
//! taskbar is hidden and before Hexway's tray is first, while the shell's
//! appbar calls still reach Explorer. The self-checks of Explorer's other
//! touches run there and once the tray is first; one that fails gives back
//! too. A give-back shows the taskbar
//! before anything else, lets the tray go, and puts auto-hide back last,
//! checking it landed; only a checked give-back writes the record clean, so
//! a failed one is tried again at the next start. A record that cannot be
//! read changes no persistent setting.

// -- Std Imports --
use std::time::Duration;

// -- Crate Imports --
use super::touch_check::{ShellTouch, TakeStage};
use crate::config::{Hold, LastEnd, SetAside};

/// The `ABM_GETSTATE` bit for "Automatically hide the taskbar".
pub(in crate::app) const AUTO_HIDE: u32 = 1;
/// How long a give-back waits before it sets auto-hide once more.
pub(in crate::app) const RETRY_AFTER: Duration = Duration::from_secs(2);

/// What taking and giving back ask of Windows, the tray and the record.
pub(in crate::app) trait ShellHands {
    /// The Windows taskbar's auto-hide bits now, `None` when unread.
    fn taskbar_state(&mut self) -> Option<u32>;
    fn set_taskbar_state(&mut self, bits: u32);
    /// Wait, bounded, for Explorer to release the strips its taskbar
    /// reserves, once auto-hide is set.
    fn await_release(&mut self);
    /// Hide every window of the Windows taskbar. Returns whether one was.
    fn hide_taskbars(&mut self) -> bool;
    /// Wait, bounded, for the Windows taskbar's main window to read hidden
    /// once its hide was asked. Returns whether it does.
    fn await_hidden(&mut self) -> bool;
    fn show_taskbars(&mut self);
    /// Hide the windows of the Windows taskbar of the Explorer process
    /// `explorer` that show now, `by` naming the look for the trace. Returns
    /// how many there were.
    fn hide_shown_taskbars(&mut self, explorer: u32, by: &'static str) -> usize;
    /// Start hearing Explorer show a window of its taskbar.
    fn watch_shows(&mut self);
    fn stop_watching_shows(&mut self);
    /// Whether the Windows taskbar's main window is hidden now.
    fn taskbar_hidden(&mut self) -> bool;
    /// Negotiate every bar's band again with the shell.
    fn settle_bands(&mut self);
    /// Take the tray role. Returns whether Hexway's tray now holds it.
    fn take_tray(&mut self) -> bool;
    fn give_back_tray(&mut self);
    /// Have a guardian process watch this one, so the taskbar comes back if
    /// it ends holding it. Returns whether one watches.
    fn start_guardian(&mut self) -> bool;
    /// Write `hold` to the record and read it back. Returns whether it is
    /// there.
    fn write_hold(&mut self, hold: &Hold) -> bool;
    /// Keep in the held record that its hold ended as `end`, the give-back
    /// not checked yet, so whoever settles it later records that end.
    fn note_end(&mut self, end: LastEnd);
    /// Write the hold released with `end`. Returns whether it landed.
    fn write_release(&mut self, end: LastEnd) -> bool;
    /// Rename the record out of the way as `kind`, never deleting it.
    fn set_record_aside(&mut self, kind: SetAside);
    fn pause(&mut self, wait: Duration);
    /// Run the self-checks of Explorer's touches a take makes at `stage`.
    /// Returns the first that failed.
    fn check_touches(&mut self, _stage: TakeStage) -> Result<(), ShellTouch> {
        Ok(())
    }
    /// The touch whose check a debug build forces to fail.
    fn forced_failure(&mut self) -> Option<ShellTouch> {
        None
    }
}

/// Why a take changed nothing in the end.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(in crate::app) enum TakeRefusal {
    /// The taskbar's state could not be read, or an earlier give-back not be
    /// checked: nothing to record.
    StateUnread,
    /// No guardian watches Hexway: nothing would put the taskbar back if
    /// Hexway were ended, so nothing is recorded.
    NoGuardian,
    /// The record could not be written and read back.
    NoRecord,
    /// Auto-hide did not read back as the take set it; what was set is put
    /// back.
    StateNotApplied,
    /// There was no Windows taskbar to hide, or its main window did not read
    /// hidden within the wait; what was set is put back.
    NotHidden,
    /// Hexway's tray could not take the role: a taskbar with no tray is no
    /// taskbar, so what was set is put back.
    NoTray,
    /// The self-check of one of Explorer's touches failed: Windows changed
    /// it, so what was set is put back.
    WindowsChanged(ShellTouch),
}

impl TakeRefusal {
    /// The touch whose check refused the take: auto-hide not reading back is
    /// `AutoHide`'s, a hide that does not land `HideWindows`'.
    pub(in crate::app) fn touch(self) -> Option<ShellTouch> {
        match self {
            TakeRefusal::StateNotApplied => Some(ShellTouch::AutoHide),
            TakeRefusal::NotHidden => Some(ShellTouch::HideWindows),
            TakeRefusal::WindowsChanged(touch) => Some(touch),
            _ => None,
        }
    }
}

/// How a give-back went.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(in crate::app) struct GiveBack {
    /// Auto-hide reads as put back, or nothing was to be put back.
    pub(in crate::app) put_back: bool,
    /// The record says released.
    pub(in crate::app) recorded: bool,
}

/// Whether a take that found the state `before` waits for Explorer to
/// release its taskbar's strips: not when auto-hide was already on, since
/// setting it changes nothing.
pub(in crate::app) fn awaits_release(before: u32) -> bool {
    before & AUTO_HIDE == 0
}

/// Take the Windows taskbar's place for the process `owner` (its id and
/// start time) at `now`, in seconds since 1970 UTC: read, have a guardian
/// watch, record, watch,
/// set, wait for the strips to be released, check auto-hide reads back as
/// set, hide, wait for the main window to read hidden, settle the bands,
/// check what must hold before the tray is first, take the tray, check what
/// must hold once it is; a take whose auto-hide does not land, that does not
/// hide, whose tray is not taken or whose check fails stops watching and
/// gives everything back.
pub(in crate::app) fn take_over(hands: &mut impl ShellHands, owner: (u32, u64), now: i64) -> Result<Hold, TakeRefusal> {
    let before = hands.taskbar_state().ok_or(TakeRefusal::StateUnread)?;
    let forced = hands.forced_failure();
    let hold = Hold { owner_id: owner.0, owner_started: owner.1, before, applied: before | AUTO_HIDE, taken_at: now };
    if !hands.start_guardian() {
        return Err(TakeRefusal::NoGuardian);
    }
    if !hands.write_hold(&hold) {
        return Err(TakeRefusal::NoRecord);
    }
    hands.watch_shows();
    hands.set_taskbar_state(hold.applied);
    if awaits_release(before) {
        hands.await_release();
    }
    if hands.taskbar_state() != Some(hold.applied) || forced == Some(ShellTouch::AutoHide) {
        return Err(refuse(hands, before, TakeRefusal::StateNotApplied));
    }
    if !hands.hide_taskbars() || !hands.await_hidden() || forced == Some(ShellTouch::HideWindows) {
        return Err(refuse(hands, before, TakeRefusal::NotHidden));
    }
    hands.settle_bands();
    if let Err(touch) = hands.check_touches(TakeStage::BeforeTray) {
        return Err(refuse(hands, before, TakeRefusal::WindowsChanged(touch)));
    }
    if !hands.take_tray() {
        return Err(refuse(hands, before, TakeRefusal::NoTray));
    }
    if let Err(touch) = hands.check_touches(TakeStage::AfterTray) {
        return Err(refuse(hands, before, TakeRefusal::WindowsChanged(touch)));
    }
    Ok(hold)
}

/// End a take as `refusal` once it set something: stop watching, give back
/// what it changed, the state found `before` put back.
fn refuse(hands: &mut impl ShellHands, before: u32, refusal: TakeRefusal) -> TakeRefusal {
    hands.stop_watching_shows();
    give_back(hands, Some(before), LastEnd::Clean);
    refusal
}

/// Hide a restarted Explorer's taskbar again for `hold`: its new taskbar
/// reads auto-hide off and reserves its strips, so auto-hide is set as the
/// hold applied it, the strips get their bounded wait, the new windows hide,
/// and the new process is listened to.
pub(in crate::app) fn rehide_after_restart(hands: &mut impl ShellHands, hold: &Hold) {
    hands.set_taskbar_state(hold.applied);
    hands.await_release();
    hands.hide_taskbars();
    hands.watch_shows();
}

/// Give the Windows taskbar back: show it, let the tray go, then put
/// auto-hide back to `original` when it is known, checked and tried once
/// more; a checked give-back records the release with `end`. An end that is
/// known is noted before the wait, since the process may not outlast it.
pub(in crate::app) fn give_back(hands: &mut impl ShellHands, original: Option<u32>, end: LastEnd) -> GiveBack {
    hands.show_taskbars();
    hands.give_back_tray();
    let put_back = match original {
        None => true,
        Some(original) => {
            hands.set_taskbar_state(original);
            hands.taskbar_state() == Some(original) || {
                if end != LastEnd::Unknown {
                    hands.note_end(end);
                }
                hands.pause(RETRY_AFTER);
                hands.set_taskbar_state(original);
                hands.taskbar_state() == Some(original)
            }
        }
    };
    let recorded = put_back && hands.write_release(end);
    GiveBack { put_back, recorded }
}

/// What to put back for `hold`, the taskbar's state reading `live`: when it
/// still reads as Hexway set it, the state found before; when someone
/// changed it since, their newer choice stands.
pub(in crate::app) fn original_of(hold: &Hold, live: Option<u32>) -> u32 {
    match live {
        Some(live) if live != hold.applied => live,
        _ => hold.before,
    }
}

/// Every way the Windows taskbar comes back.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(in crate::app) enum WayBack {
    TurnedOff,
    TrialRanOut,
    Quit,
    ClosedFromOutside,
    SessionEnd,
    ResetAll,
    /// Explorer kept showing it again at once, over and over.
    ShownAgain,
    /// Hexway's tray let the role go on its own, or failed.
    TrayLost,
    /// `hexway.exe --restore-shell`, for the uninstaller and by hand.
    RestoreCommand,
    /// Hexway's own code panicked on any thread: the restore guard puts it
    /// back.
    Panic,
    /// A start found a hold nobody gave back: Task Manager's End task, a
    /// native crash, a hang, power lost.
    NextLaunch,
    /// Hexway's guardian found Hexway ended with its hold standing: Task
    /// Manager's End task or a native crash.
    Guardian,
    /// Hexway stopped responding, and the person had its guardian end it.
    Hang,
    /// The self-check of one of Explorer's touches failed while held.
    WindowsChanged(ShellTouch),
}

impl WayBack {
    /// How the hold ended, as the record keeps it.
    pub(in crate::app) fn last_end(self) -> LastEnd {
        match self {
            WayBack::Panic | WayBack::Guardian => LastEnd::Crash,
            WayBack::Hang => LastEnd::Hang,
            // Nothing says how a hold nobody gave back ended.
            WayBack::NextLaunch | WayBack::RestoreCommand => LastEnd::Unknown,
            _ => LastEnd::Clean,
        }
    }
}
