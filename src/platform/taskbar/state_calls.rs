//! The order of the reads and sets of the Windows taskbar's auto-hide, each
//! a call that waits on Explorer for as long as Explorer takes. One call is
//! under way at a time and the next goes once it ended, so a set that lands
//! late never overtakes a newer one. A set not sent yet gives way to a newer
//! one and is otherwise never dropped, even once its caller stopped waiting;
//! a read nobody waits for any more is. While a call is under way past a
//! caller's wait, a new read is refused at once rather than queued behind
//! it. Pure: the thread that makes the calls is `state_line.rs`'s.

// -- Std Imports --
use std::collections::VecDeque;

/// One call to Explorer about auto-hide.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum StateCall {
    Read,
    Set(u32),
}

/// A call's number, by which its caller finds how it ended.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct Ticket(u64);

/// How a call its caller waited for ended.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum CallEnd {
    /// It was made: the bits a read found, `None` for a read not answered
    /// or a set.
    Made(Option<u32>),
    /// A newer set took its place before it was sent.
    Replaced,
}

/// A call asked for, not ended yet.
#[derive(Clone, Copy, Debug)]
struct Asked {
    ticket: Ticket,
    call: StateCall,
    /// Its caller still waits for its end.
    waited: bool,
}

/// The calls asked for and the one under way.
#[derive(Debug)]
pub(super) struct StateCalls {
    numbered: u64,
    under_way: Option<Asked>,
    /// The call under way outlasted a caller's wait.
    late: bool,
    queued: VecDeque<Asked>,
    /// The ends not picked up yet, of calls still waited for.
    ended: Vec<(Ticket, CallEnd)>,
}

impl StateCalls {
    pub(super) const fn new() -> StateCalls {
        StateCalls { numbered: 0, under_way: None, late: false, queued: VecDeque::new(), ended: Vec::new() }
    }

    /// Ask for `call`. A set takes the place of one not sent yet; a read is
    /// refused, with `None`, while the call under way is late.
    pub(super) fn ask(&mut self, call: StateCall) -> Option<Ticket> {
        match call {
            StateCall::Read if self.late => return None,
            StateCall::Read => {}
            StateCall::Set(_) => self.replace_queued_set(),
        }
        self.numbered += 1;
        let ticket = Ticket(self.numbered);
        self.queued.push_back(Asked { ticket, call, waited: true });
        Some(ticket)
    }

    fn replace_queued_set(&mut self) {
        let Some(at) = self.queued.iter().position(|asked| matches!(asked.call, StateCall::Set(_))) else {
            return;
        };
        if let Some(replaced) = self.queued.remove(at).filter(|replaced| replaced.waited) {
            self.ended.push((replaced.ticket, CallEnd::Replaced));
        }
    }

    /// The call to make now, which is under way from here on; `None` while
    /// one is, or with none asked for.
    pub(super) fn begin(&mut self) -> Option<StateCall> {
        if self.under_way.is_some() {
            return None;
        }
        self.under_way = self.queued.pop_front();
        self.under_way.map(|asked| asked.call)
    }

    /// The call under way ended, a read with `answer`.
    pub(super) fn end(&mut self, answer: Option<u32>) {
        self.late = false;
        if let Some(asked) = self.under_way.take().filter(|asked| asked.waited) {
            self.ended.push((asked.ticket, CallEnd::Made(answer)));
        }
    }

    /// How the call `ticket` ended, once it has.
    pub(super) fn take_end(&mut self, ticket: Ticket) -> Option<CallEnd> {
        let at = self.ended.iter().position(|(ended, _)| *ended == ticket)?;
        Some(self.ended.swap_remove(at).1)
    }

    /// The caller of `ticket` waits no longer: whatever is under way is
    /// late, a queued read is dropped, and a queued set still goes.
    pub(super) fn give_up(&mut self, ticket: Ticket) {
        self.ended.retain(|(ended, _)| *ended != ticket);
        self.late = self.under_way.is_some();
        self.queued.retain(|asked| asked.ticket != ticket || asked.call != StateCall::Read);
        for asked in self.queued.iter_mut().chain(self.under_way.as_mut()) {
            asked.waited &= asked.ticket != ticket;
        }
    }
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::{CallEnd, StateCall, StateCalls};

    #[test]
    fn calls_go_one_at_a_time_in_the_order_asked() {
        let mut calls = StateCalls::new();
        let set = calls.ask(StateCall::Set(3)).expect("queued");
        let read = calls.ask(StateCall::Read).expect("queued");
        assert_eq!(calls.begin(), Some(StateCall::Set(3)));
        assert_eq!(calls.begin(), None, "one under way at a time");
        assert_eq!(calls.take_end(set), None, "not ended yet");
        calls.end(None);
        assert_eq!(calls.take_end(set), Some(CallEnd::Made(None)));
        assert_eq!(calls.begin(), Some(StateCall::Read));
        calls.end(Some(3));
        assert_eq!(calls.take_end(read), Some(CallEnd::Made(Some(3))));
        assert_eq!(calls.take_end(read), None, "an end is picked up once");
        assert_eq!(calls.begin(), None);
    }

    #[test]
    fn a_read_is_refused_while_a_late_call_is_under_way_and_goes_again_once_it_ended() {
        let mut calls = StateCalls::new();
        let stuck = calls.ask(StateCall::Read).expect("queued");
        calls.begin();
        calls.give_up(stuck);
        assert_eq!(calls.ask(StateCall::Read), None);
        assert_eq!(calls.ask(StateCall::Read), None, "each at once, none queued");
        calls.end(Some(1));
        assert_eq!(calls.take_end(stuck), None, "an answer too late is nobody's");
        assert_eq!(calls.begin(), None);
        assert!(calls.ask(StateCall::Read).is_some());
    }

    #[test]
    fn a_newer_set_replaces_one_not_sent_and_never_the_one_under_way() {
        let mut calls = StateCalls::new();
        let first = calls.ask(StateCall::Set(3)).expect("queued");
        calls.begin();
        calls.give_up(first);
        let second = calls.ask(StateCall::Set(1)).expect("a set is never refused");
        let third = calls.ask(StateCall::Set(2)).expect("a set is never refused");
        assert_eq!(calls.take_end(second), Some(CallEnd::Replaced));
        calls.end(None);
        assert_eq!(calls.begin(), Some(StateCall::Set(2)), "the newest, after the one that was late");
        calls.end(None);
        assert_eq!(calls.take_end(third), Some(CallEnd::Made(None)));
        assert_eq!(calls.begin(), None, "the replaced one never goes");
    }

    #[test]
    fn a_set_its_caller_gave_up_on_still_goes_and_a_read_does_not() {
        let mut calls = StateCalls::new();
        calls.ask(StateCall::Read).expect("queued");
        calls.begin();
        let set = calls.ask(StateCall::Set(2)).expect("queued");
        let read = calls.ask(StateCall::Read).expect("not late yet");
        calls.give_up(read);
        calls.give_up(set);
        calls.end(Some(3));
        assert_eq!(calls.begin(), Some(StateCall::Set(2)));
        calls.end(None);
        assert_eq!(calls.take_end(set), None);
        assert_eq!(calls.begin(), None);
    }

    #[test]
    fn a_newer_set_goes_after_the_reads_asked_before_it() {
        let mut calls = StateCalls::new();
        calls.ask(StateCall::Set(3));
        calls.ask(StateCall::Read);
        calls.ask(StateCall::Set(2));
        assert_eq!(calls.begin(), Some(StateCall::Read));
        calls.end(Some(2));
        assert_eq!(calls.begin(), Some(StateCall::Set(2)));
    }

    #[test]
    fn a_caller_giving_up_on_a_queued_call_makes_the_one_under_way_late_but_keeps_its_end() {
        let mut calls = StateCalls::new();
        let first = calls.ask(StateCall::Set(3)).expect("queued");
        calls.begin();
        let read = calls.ask(StateCall::Read).expect("queued");
        calls.give_up(read);
        assert_eq!(calls.ask(StateCall::Read), None);
        calls.end(None);
        assert_eq!(calls.take_end(first), Some(CallEnd::Made(None)), "its own caller still waits");
    }
}
