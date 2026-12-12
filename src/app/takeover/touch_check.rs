//! What Hexway asks of Explorer with no documented contract, one touch each,
//! and the verdict of each touch's self-check from what was seen. A failed
//! check fails safe: a take does not stand, a hold gives the taskbar back,
//! a tray command gives way to its chord for the session, badges stop being
//! taken, and each says so in one line naming the touch and the Windows
//! build. Every check runs again at every take; nothing is remembered per
//! build. The probe icon unanswered twice is inconclusive and holds, saying
//! so in one line. A debug build can force one touch's check to fail. Pure;
//! the looks are `platform`'s.

// -- Std Imports --
use std::time::Duration;

// -- Crate Imports --
use crate::platform::{CopyReading, SystemPanel, TrayCommandLook};
use crate::tray::{ExplorerAnswer, IconProbe, ProbeReading};

/// The variable a debug build reads to force one touch's check to fail.
#[cfg(debug_assertions)]
const FORCE_VARIABLE: &str = "HEXWAY_SELF_CHECK_FAIL";
/// More unheard shows than this within `UNHEARD_SPAN` give the taskbar back.
pub(in crate::app) const UNHEARD_LIMIT: usize = 5;
pub(in crate::app) const UNHEARD_SPAN: Duration = Duration::from_secs(60);
/// How long a tray command has to open what it opens.
pub(in crate::app) const COMMAND_WAIT: Duration = Duration::from_secs(1);

/// One thing Hexway asks of Explorer that no document promises.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(in crate::app) enum ShellTouch {
    /// `ABM_SETSTATE` sets the taskbar's auto-hide, read back before the hide.
    AutoHide,
    /// The taskbar's windows, found by class, hide with `ShowWindowAsync`.
    HideWindows,
    /// Explorer showing a hidden taskbar window raises `EVENT_OBJECT_SHOW`.
    ShowEvents,
    /// Apps find the first `Shell_TrayWnd`, Hexway's once raised.
    FirstTray,
    /// Shell32's icon message and rect request still read as decoded.
    IconLayouts,
    /// Explorer still takes what the tray passes on.
    Forwarding,
    /// The bars' hand-built 64-byte appbar copy still reads as shell32's.
    AppbarCopy,
    /// Explorer's tray commands 401 and 407 open the Run dialog and the
    /// desktop.
    TrayCommands,
    /// Explorer's tray names a window for the taskbar list's calls.
    Taskband,
    /// The keyboard comes back from the hidden taskbar when it took it.
    KeyboardBack,
}

impl ShellTouch {
    #[cfg(any(debug_assertions, test))]
    pub(in crate::app) const ALL: [ShellTouch; 10] = [
        ShellTouch::AutoHide,
        ShellTouch::HideWindows,
        ShellTouch::ShowEvents,
        ShellTouch::FirstTray,
        ShellTouch::IconLayouts,
        ShellTouch::Forwarding,
        ShellTouch::AppbarCopy,
        ShellTouch::TrayCommands,
        ShellTouch::Taskband,
        ShellTouch::KeyboardBack,
    ];

    /// The touch's name in lines, traces and `HEXWAY_SELF_CHECK_FAIL`.
    pub(in crate::app) fn name(self) -> &'static str {
        match self {
            ShellTouch::AutoHide => "auto_hide",
            ShellTouch::HideWindows => "hide_windows",
            ShellTouch::ShowEvents => "show_events",
            ShellTouch::FirstTray => "first_tray",
            ShellTouch::IconLayouts => "icon_layouts",
            ShellTouch::Forwarding => "forwarding",
            ShellTouch::AppbarCopy => "appbar_copy",
            ShellTouch::TrayCommands => "tray_commands",
            ShellTouch::Taskband => "taskband",
            ShellTouch::KeyboardBack => "keyboard_back",
        }
    }
}

/// Where a take runs its checks: before Hexway's tray is first, while the
/// shell's calls still reach Explorer, and once it is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(in crate::app) enum TakeStage {
    BeforeTray,
    AfterTray,
}

/// The touch `value` names, ASCII case and spaces aside; `None` for any
/// other.
#[cfg(any(debug_assertions, test))]
pub(in crate::app) fn forced_touch_of(value: Option<&str>) -> Option<ShellTouch> {
    let value = value?.trim();
    ShellTouch::ALL.into_iter().find(|touch| touch.name().eq_ignore_ascii_case(value))
}

/// The touch whose check a debug build forces to fail:
/// `HEXWAY_SELF_CHECK_FAIL` set to one of `auto_hide`, `hide_windows`,
/// `show_events`, `first_tray`, `icon_layouts`, `forwarding`,
/// `appbar_copy`, `tray_commands`, `taskband` or `keyboard_back`. Read once.
/// A release build never reads it.
#[cfg(debug_assertions)]
pub(in crate::app) fn forced_failure() -> Option<ShellTouch> {
    static FORCED: std::sync::OnceLock<Option<ShellTouch>> = std::sync::OnceLock::new();
    *FORCED.get_or_init(|| forced_touch_of(std::env::var(FORCE_VARIABLE).ok().as_deref()))
}

#[cfg(not(debug_assertions))]
pub(in crate::app) fn forced_failure() -> Option<ShellTouch> {
    None
}

/// The verdict on `touch`, seen to hold when `holds`, unless `forced` names
/// it.
pub(in crate::app) fn verdict(touch: ShellTouch, holds: bool, forced: Option<ShellTouch>) -> Result<(), ShellTouch> {
    if holds && forced != Some(touch) { Ok(()) } else { Err(touch) }
}

/// The verdict on the appbar copy: every message asked both ways brought
/// back the same rectangle.
pub(in crate::app) fn judge_appbar_copy(readings: &[CopyReading], forced: Option<ShellTouch>) -> Result<(), ShellTouch> {
    let agree = readings.iter().all(|reading| reading.through_copy == Some(reading.through_shell));
    verdict(ShellTouch::AppbarCopy, agree, forced)
}

/// What a probe icon that failed neither check showed.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(in crate::app) enum ProbeVerdict {
    Held,
    /// The tray or Explorer did not answer in time, so the touch could not
    /// be told either way.
    Inconclusive(ShellTouch),
}

/// The verdict on one probe icon: the tray read it as sent, then Explorer
/// answered its add and delete TRUE. A payload read otherwise or a FALSE
/// fails; a payload or an answer that never came is inconclusive.
pub(in crate::app) fn judge_icon_probe(probe: &IconProbe, forced: Option<ShellTouch>) -> Result<ProbeVerdict, ShellTouch> {
    let reading = probe.reading();
    verdict(ShellTouch::IconLayouts, reading != ProbeReading::Changed, forced)?;
    let answer = probe.forwarded();
    verdict(ShellTouch::Forwarding, answer != ExplorerAnswer::Refused, forced)?;
    Ok(match (reading, answer) {
        (ProbeReading::Pending, _) => ProbeVerdict::Inconclusive(ShellTouch::IconLayouts),
        (_, ExplorerAnswer::Unanswered) => ProbeVerdict::Inconclusive(ShellTouch::Forwarding),
        _ => ProbeVerdict::Held,
    })
}

/// The verdict on the probe icon `probe` sends, sent once more when the
/// first was inconclusive.
pub(in crate::app) fn judge_icon_probes(mut probe: impl FnMut() -> IconProbe, forced: Option<ShellTouch>) -> Result<ProbeVerdict, ShellTouch> {
    match judge_icon_probe(&probe(), forced)? {
        ProbeVerdict::Held => Ok(ProbeVerdict::Held),
        ProbeVerdict::Inconclusive(_) => judge_icon_probe(&probe(), forced),
    }
}

/// The taskbar windows found shown with no show event heard, on the
/// takeover's clock, while one hold stands.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(in crate::app) struct UnheardShows {
    at: Vec<Duration>,
}

impl UnheardShows {
    /// `count` were found at `now`.
    pub(in crate::app) fn note(&mut self, count: u32, now: Duration) {
        self.forget_before(now);
        let room = (UNHEARD_LIMIT + 1).saturating_sub(self.at.len());
        self.at.extend(std::iter::repeat_n(now, (count as usize).min(room)));
    }

    /// Whether more than `UNHEARD_LIMIT` fell within `UNHEARD_SPAN` of `now`:
    /// Explorer shows its taskbar where Hexway no longer hears it.
    pub(in crate::app) fn too_many(&mut self, now: Duration) -> bool {
        self.forget_before(now);
        self.at.len() > UNHEARD_LIMIT
    }

    fn forget_before(&mut self, now: Duration) {
        self.at.retain(|at| now.saturating_sub(*at) < UNHEARD_SPAN);
    }
}

/// Where a tray command's look stands.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(in crate::app) enum CommandStep {
    /// It opened what it opens, or nothing can tell.
    Opened,
    /// Not yet; look again.
    Waiting,
    /// Nothing opened within `COMMAND_WAIT`.
    Failed,
}

/// The step of a tray command's look: the Run dialog is a dialog of
/// Explorer's in front; the desktop is in front, or was before, when the
/// command brings the windows back and nothing can tell.
pub(in crate::app) fn judge_tray_command(look: &TrayCommandLook, forced: Option<ShellTouch>) -> CommandStep {
    let opened = match look.panel {
        SystemPanel::RunDialog => look.explorer_dialog_now,
        SystemPanel::Desktop => look.desktop_now || look.desktop_before,
        SystemPanel::ClipboardHistory | SystemPanel::Emoji | SystemPanel::Notifications => true,
    };
    match verdict(ShellTouch::TrayCommands, opened, forced) {
        Ok(()) => CommandStep::Opened,
        Err(_) if look.waited < COMMAND_WAIT => CommandStep::Waiting,
        Err(_) => CommandStep::Failed,
    }
}

/// What a failed check led to.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(in crate::app) enum TouchOutcome {
    NotHidden,
    GivenBack,
    ChordInstead,
    BadgesOff,
}

/// The one line a failed check of `touch` says, on stderr and in
/// `shell-bands.log`, on Windows build `build`.
pub(in crate::app) fn touch_failed_line(touch: ShellTouch, build: Option<u32>, outcome: TouchOutcome) -> String {
    let (touch, build) = (touch.name(), build.map_or_else(|| "unread".to_owned(), |build| build.to_string()));
    match outcome {
        TouchOutcome::NotHidden => format!(
            "hexway: self-check: {touch} no longer works as Hexway expects on Windows build {build}, so the Windows taskbar was not hidden"
        ),
        TouchOutcome::GivenBack => format!(
            "hexway: self-check: {touch} no longer works as Hexway expects on Windows build {build}, so the Windows taskbar is given back"
        ),
        TouchOutcome::ChordInstead => format!(
            "hexway: self-check: {touch} no longer works as Hexway expects on Windows build {build}, so the desktop and the Run dialog open by their shortcuts for this session"
        ),
        TouchOutcome::BadgesOff => format!(
            "hexway: self-check: {touch} no longer works as Hexway expects on Windows build {build}, so apps' badges stay off while Hexway holds the taskbar"
        ),
    }
}

/// The detail of the trace line for a failed check of `touch`.
pub(in crate::app) fn touch_detail(touch: ShellTouch, build: Option<u32>) -> String {
    let build = build.map_or_else(|| "unread".to_owned(), |build| build.to_string());
    format!("(touch={} build={build})", touch.name())
}

/// The one line on stderr for a check of `touch` that could not tell either
/// way, on Windows build `build`.
pub(in crate::app) fn touch_inconclusive_line(touch: ShellTouch, build: Option<u32>) -> String {
    let (touch, build) = (touch.name(), build.map_or_else(|| "unread".to_owned(), |build| build.to_string()));
    format!("hexway: self-check: {touch} could not be checked on Windows build {build}: the probe icon went unanswered twice, so it is taken to hold")
}
