//! How far a Hexway just opened has come, seen from outside: the mark its host
//! carries once it has started, or its process gone before that.

// -- Std Imports --
use std::time::Duration;

// -- Crate Imports --
use crate::platform::program_identity::HEXWAY;
use crate::platform::single_instance::{OtherPhase, hosts_of, phase_of};
use super::process_end::wait_for_process_end;

/// How far an opened Hexway has come.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum StartSeen {
    Started,
    Starting,
    /// Its process ended, and no other Hexway is there.
    Ended,
}

/// Look at the Hexway opened as `process_id`. One that let another Hexway
/// win counts as that one.
pub fn see_start(process_id: u32) -> StartSeen {
    let ended = wait_for_process_end(process_id, Duration::ZERO);
    seen(ended, hosts_of(&HEXWAY).into_iter().map(|(host, _)| phase_of(&HEXWAY, host)))
}

/// What a process that has `ended` or not, and the phase of every Hexway's
/// host, come to. The process is read first, so one that ends in between is
/// met at the next look.
fn seen(ended: bool, hosts: impl Iterator<Item = OtherPhase>) -> StartSeen {
    let phases: Vec<OtherPhase> = hosts.collect();
    if phases.contains(&OtherPhase::Started) {
        StartSeen::Started
    } else if ended && phases.is_empty() {
        StartSeen::Ended
    } else {
        StartSeen::Starting
    }
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::{OtherPhase, StartSeen, seen};

    #[test]
    fn a_start_is_the_mark_alone_and_a_process_gone_with_no_host_has_ended() {
        assert_eq!(seen(false, [].into_iter()), StartSeen::Starting, "its host is not made yet");
        assert_eq!(seen(false, [OtherPhase::Starting].into_iter()), StartSeen::Starting);
        assert_eq!(seen(false, [OtherPhase::Started].into_iter()), StartSeen::Started);
        assert_eq!(seen(true, [].into_iter()), StartSeen::Ended);
        assert_eq!(seen(true, [OtherPhase::Starting].into_iter()), StartSeen::Starting, "it let another one win");
        assert_eq!(seen(true, [OtherPhase::Started].into_iter()), StartSeen::Started);
    }
}
