//! `hexway.exe --guardian <pid> <started>`: Hexway's guardian, which a
//! Hexway starts just before it records a hold of the Windows taskbar. It
//! takes the mutex that allows one guardian per Hexway, opens that Hexway to
//! wait on its end, and only then creates its hidden host, which is how the
//! Hexway knows it watches. It holds nothing: it never hides the taskbar,
//! never takes the tray and never writes a hold. When its Hexway ends with
//! the hold standing, it puts the taskbar back from the record as the next
//! start would, under the settle lock, the end recorded as a crash so that
//! start never hides the taskbar again by itself; then it ends. Told the
//! taskbar was given back, it ends once the record no longer names its
//! Hexway. While it watches, it looks at Hexway's threads without waking
//! them and, once Hexway stopped responding, asks the person whether to end
//! it; a Hexway ended so is recorded as a hang. What it does leaves a line
//! on stderr and in `shell-bands.log`.

// Submodules.
mod guard_judge;
mod hang_judge;
#[cfg(test)]
mod hang_judge_tests;
mod hang_watch;
mod question_words;

// -- Std Imports --
use std::process::ExitCode;

// -- Crate Imports --
use crate::app::takeover::{
    BY_GUARDIAN, BandsLog, LOG_FILE_NAME, SETTLE_WAIT, WayBack, process_hands, settle, settled_detail, unix_now,
};
use crate::config::default_restore_path;
use crate::platform::{
    GUARDIAN, GuardWake, GuardianHost, GuardianMutex, SettleLock, WatchedHexway, process_runs, set_program_identity,
    trace_start,
};
use guard_judge::{GuardEvent, GuardStep, first_event, judge, lock_held_line, record_view, settled_line};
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
        act(event, owner, WayBack::Guardian);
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
        let step = act(event, owner, hang.way_back());
        trace_start("guardian woken", || format!("(event={event:?} step={step:?})"));
        if step != GuardStep::Wait {
            return ExitCode::SUCCESS;
        }
    }
}

/// Act on `event` for the Hexway `owner` as the record says, a hold put back
/// recorded as ended by `way`. A Hexway that ended is judged under the
/// settle lock, so a start, a setup or the restore command never settles
/// beside the guardian; one that holds the lock past the wait has the record
/// in hand, and the guardian leaves it to them.
fn act(event: GuardEvent, owner: (u32, u64), way: WayBack) -> GuardStep {
    let lock = match event {
        GuardEvent::HexwayEnded => match SettleLock::take_within(SETTLE_WAIT) {
            Some(lock) => Some(lock),
            None => {
                say(&lock_held_line(unix_now()));
                return GuardStep::End;
            }
        },
        GuardEvent::Released | GuardEvent::QuitAsked => None,
    };
    // No `%LOCALAPPDATA%`: no record, so Hexway never held the taskbar.
    let Some(mut hands) = process_hands() else {
        return GuardStep::End;
    };
    let read = hands.read_record();
    let step = judge(event, record_view(&read, owner));
    if step == GuardStep::Settle {
        let settled = settle(&mut hands, &read, way.last_end(), process_runs);
        drop(lock);
        trace_start("record settled", || settled_detail(settled, BY_GUARDIAN));
        say(&settled_line(settled, unix_now()));
        return GuardStep::End;
    }
    step
}

/// Say `line` on stderr and in `shell-bands.log` beside the record.
fn say(line: &str) {
    let path = default_restore_path().map(|record| record.with_file_name(LOG_FILE_NAME));
    BandsLog::default().write(path.as_deref(), &[line.to_owned()]);
}
