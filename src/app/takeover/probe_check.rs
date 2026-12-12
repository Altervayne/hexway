//! The verdict on the probe icon a take sends through Hexway's tray: its
//! layouts and Explorer's forwarding, each judged only on calls that
//! reached Hexway's tray window. A probe that went unanswered, or that ran
//! while Hexway's tray window did not stay first, is inconclusive and sent
//! once more; inconclusive twice, it holds, saying so in one line. Pure; the
//! probe is `platform`'s.

// -- Crate Imports --
use super::touch_check::{ShellTouch, verdict};
use crate::tray::{ExplorerAnswer, IconProbe, ProbePlace, ProbeReading};

/// What a probe icon that failed neither check showed.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(in crate::app) enum ProbeVerdict {
    Held,
    /// The touch could not be told either way, for the reason given.
    Inconclusive(ShellTouch, ProbeDoubt),
}

/// Why a probe icon could not tell its touch either way.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(in crate::app) enum ProbeDoubt {
    /// The tray or Explorer did not answer in time.
    Unanswered,
    /// Hexway's tray window lost first place during the probe, so a call
    /// may have gone to Explorer's.
    TrayMoved,
    /// Hexway's tray window never stayed first long enough to send it.
    TrayUnsettled,
}

/// The verdict on one probe icon: the tray read it as sent, then Explorer
/// answered its add and delete TRUE. A payload read otherwise or a FALSE
/// fails; a payload or an answer that never came is inconclusive, and so is
/// any probe short of that while Hexway's tray window did not stay first,
/// unless a forced failure names it.
pub(in crate::app) fn judge_icon_probe(probe: &IconProbe, forced: Option<ShellTouch>) -> Result<ProbeVerdict, ShellTouch> {
    let judged = judge_probe_calls(probe, forced);
    let doubt = match probe.place {
        ProbePlace::Held => return judged,
        ProbePlace::Lost => ProbeDoubt::TrayMoved,
        ProbePlace::Unsettled => ProbeDoubt::TrayUnsettled,
    };
    match judged {
        Ok(ProbeVerdict::Held) => judged,
        Err(touch) if forced == Some(touch) => judged,
        _ => Ok(ProbeVerdict::Inconclusive(ShellTouch::IconLayouts, doubt)),
    }
}

/// The verdict on one probe icon's calls, as if they all reached Hexway's tray.
fn judge_probe_calls(probe: &IconProbe, forced: Option<ShellTouch>) -> Result<ProbeVerdict, ShellTouch> {
    let reading = probe.reading();
    verdict(ShellTouch::IconLayouts, reading != ProbeReading::Changed, forced)?;
    let answer = probe.forwarded();
    verdict(ShellTouch::Forwarding, answer != ExplorerAnswer::Refused, forced)?;
    Ok(match (reading, answer) {
        (ProbeReading::Pending, _) => ProbeVerdict::Inconclusive(ShellTouch::IconLayouts, ProbeDoubt::Unanswered),
        (_, ExplorerAnswer::Unanswered) => ProbeVerdict::Inconclusive(ShellTouch::Forwarding, ProbeDoubt::Unanswered),
        _ => ProbeVerdict::Held,
    })
}

/// The verdict on one probe icon as its trace line names it: `held`,
/// `inconclusive` or `failed`.
pub(in crate::app) fn probe_verdict_word(probe: &IconProbe, forced: Option<ShellTouch>) -> &'static str {
    match judge_icon_probe(probe, forced) {
        Ok(ProbeVerdict::Held) => "held",
        Ok(ProbeVerdict::Inconclusive(..)) => "inconclusive",
        Err(_) => "failed",
    }
}

/// The verdict on the probe icon `probe` sends, sent once more when the
/// first was inconclusive. Two inconclusive probes are unanswered only when
/// both were.
pub(in crate::app) fn judge_icon_probes(mut probe: impl FnMut() -> IconProbe, forced: Option<ShellTouch>) -> Result<ProbeVerdict, ShellTouch> {
    let ProbeVerdict::Inconclusive(_, first) = judge_icon_probe(&probe(), forced)? else {
        return Ok(ProbeVerdict::Held);
    };
    Ok(match judge_icon_probe(&probe(), forced)? {
        ProbeVerdict::Inconclusive(touch, ProbeDoubt::Unanswered) => ProbeVerdict::Inconclusive(touch, first),
        second => second,
    })
}

/// The one line on stderr for a check of `touch` that could not tell either
/// way, for the reason `doubt`, on Windows build `build`.
pub(in crate::app) fn touch_inconclusive_line(touch: ShellTouch, build: Option<u32>, doubt: ProbeDoubt) -> String {
    let (touch, build) = (touch.name(), build.map_or_else(|| "unread".to_owned(), |build| build.to_string()));
    match doubt {
        ProbeDoubt::Unanswered => format!(
            "hexway: self-check: {touch} could not be checked on Windows build {build}: the probe icon went unanswered twice, so it is taken to hold"
        ),
        ProbeDoubt::TrayMoved => format!(
            "hexway: self-check: {touch} could not be checked on Windows build {build}: Hexway's tray window lost first place while the probe icon was sent, so it is taken to hold"
        ),
        ProbeDoubt::TrayUnsettled => format!(
            "hexway: self-check: {touch} could not be checked on Windows build {build}: Hexway's tray window did not stay first long enough to send the probe icon, so it is taken to hold"
        ),
    }
}
