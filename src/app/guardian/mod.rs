//! `hexway.exe --guardian <pid> <started>`: Hexway's guardian, which a
//! Hexway starts just before it records a hold of the Windows taskbar. It
//! takes the mutex that allows one guardian per Hexway, opens that Hexway to
//! wait on its end, and only then creates its hidden host, which is how the
//! Hexway knows it watches. It holds nothing: it never hides the taskbar,
//! never takes the tray and never writes a hold. When its Hexway ends with
//! the hold standing, it puts the taskbar back from the record as the next
//! start would, under the settle lock, the end recorded as a crash so that
//! start never hides the taskbar again by itself; then it ends. Asked to
//! quit by a setup or the uninstaller, which settle the record themselves
//! once it is gone, it settles at most once, or shows the taskbar and leaves
//! the rest to them. Told the
//! taskbar was given back, it ends once the record no longer names its
//! Hexway. While it watches, it looks at Hexway's threads without waking
//! them and, once Hexway stopped responding, asks the person whether to end
//! it; one waiting on Explorer as either starts, or as the taskbar changes
//! hands, is spared that for a while; a Hexway ended so is recorded as a
//! hang. What it does leaves a line
//! on stderr and in `shell-bands.log`.

// Submodules.
mod guard_judge;
mod guard_settle;
#[cfg(test)]
mod guard_settle_tests;
mod hang_judge;
#[cfg(test)]
mod hang_judge_tests;
mod hang_lines;
#[cfg(test)]
mod hang_spared_tests;
mod hang_watch;
mod question_words;

// -- Std Imports --
use std::process::ExitCode;
use std::time::Duration;

// -- Crate Imports --
use crate::app::takeover::{
    BY_GUARDIAN, BandsLog, LOG_FILE_NAME, WayBack, process_hands, settled_detail, unix_now,
};
use crate::config::default_restore_path;
use crate::platform::{
    GUARDIAN, GuardWake, GuardianHost, GuardianMutex, SettleLock, WatchedHexway, process_runs, set_program_identity,
    trace_start,
};
use guard_judge::{GuardEvent, GuardStep, first_event, judge, left_line, lock_held_line, record_view, settled_line};
use guard_settle::{HoldEnd, OwnHold, end_hold};
use hang_watch::HangWatch;

/// Watch the Hexway process `process_id` that started at `started` until it
/// ends or says it gave the taskbar back, and act as the record says.
pub fn guard_hexway(process_id: u32, started: u64) -> ExitCode {
    set_program_identity(GUARDIAN);
    let owner = (process_id, started);
    let Some(_mutex) = GuardianMutex::take(process_id) else {
        trace_start("guardian refused", || format!("(hexway={process_id} reason=another_guardian)"));
        return ExitCode::FAILURE;
    };
    let watched = WatchedHexway::open(process_id, started);
    if let Some(event) = first_event(watched.is_some()) {
        act(event, owner, WayBack::Guardian, || None);
        return ExitCode::SUCCESS;
    }
    let (Some(watched), Ok(host)) = (watched, GuardianHost::create()) else {
        trace_start("guardian refused", || format!("(hexway={process_id} reason=no_host)"));
        return ExitCode::FAILURE;
    };
    trace_start("guardian watches", || format!("(hexway={process_id})"));
    let mut hang = HangWatch::new(process_id);
    loop {
        let event = match host.wait(&watched, hang.question(), hang.look_at()) {
            GuardWake::LookDue => {
                hang.look();
                continue;
            }
            GuardWake::Answered => {
                hang.hear_answer(&watched);
                continue;
            }
            GuardWake::HexwayEnded => GuardEvent::HexwayEnded,
            GuardWake::Released => GuardEvent::Released,
            GuardWake::QuitAsked => GuardEvent::QuitAsked,
        };
        if event == GuardEvent::HexwayEnded {
            hang.close();
        }
        let step = act(event, owner, hang.way_back(), || host.quit_asked_ago());
        trace_start("guardian woken", || format!("(event={event:?} step={step:?})"));
        if step != GuardStep::Wait {
            return ExitCode::SUCCESS;
        }
    }
}

/// Act on `event` for the Hexway `owner` as the record says, a hold put back
/// recorded as ended by `way`; `asked` tells how long ago a setup or the
/// uninstaller asked the guardian to quit. A Hexway that ended is judged
/// under the settle lock, so a start, a setup or the restore command never
/// settles beside the guardian; one that holds the lock past the wait has the
/// record in hand, and the guardian leaves it to them.
fn act(event: GuardEvent, owner: (u32, u64), way: WayBack, asked: impl Fn() -> Option<Duration>) -> GuardStep {
    // No `%LOCALAPPDATA%`: no record, so Hexway never held the taskbar.
    let Some(mut hands) = process_hands() else {
        return GuardStep::End;
    };
    if event != GuardEvent::HexwayEnded {
        return judge(event, record_view(&hands.read_record(), owner));
    }
    let hold = OwnHold { owner, end: way.last_end() };
    match end_hold(&mut hands, hold, |hands| hands.read_record(), asked, SettleLock::take_within, process_runs) {
        HoldEnd::Gone => {}
        HoldEnd::Settled(settled) => {
            trace_start("record settled", || settled_detail(settled, BY_GUARDIAN));
            say(&settled_line(settled, unix_now()));
        }
        HoldEnd::Left => say(&left_line(unix_now())),
        HoldEnd::LockHeld => say(&lock_held_line(unix_now())),
    }
    GuardStep::End
}

/// Say `line` on stderr and in `shell-bands.log` beside the record.
fn say(line: &str) {
    let path = default_restore_path().map(|record| record.with_file_name(LOG_FILE_NAME));
    BandsLog::default().write(path.as_deref(), &[line.to_owned()]);
}
