//! Pass-through: everything the tray window receives also goes to
//! Explorer's own tray, so Explorer's stays complete, Windows keeps showing
//! the balloons as its own notifications, and giving the role back loses
//! nothing. The tray thread replies to the app first and queues a copy; a
//! forwarding thread of its own sends the copies on in order, each under a
//! bounded wait, so neither Explorer's time nor a hung Explorer ever lands on
//! an app's call. An icon message is a notice, sent and forgotten. An appbar
//! message is a request: its answer is Explorer's, so it goes ahead of the
//! notices and the tray thread waits for it, bounded. A rect request is
//! answered from Hexway's own layout and never forwarded. The queue is
//! bounded: past it the oldest notice is dropped, and any copy that is
//! dropped or does not land marks forwarding incomplete, which giving the
//! role back answers with a `TaskbarCreated` broadcast.

// -- Std Imports --
use std::collections::VecDeque;

// -- Crate Imports --
use super::wire::PayloadKind;

/// The most copies waiting.
pub(crate) const MOST_QUEUED: usize = 256;
/// How long a notice may take to land, how long a request may, and how long
/// the tray thread waits for a request's answer, all in milliseconds and
/// together well inside the 7 s an app waits for its own call.
pub(crate) const NOTICE_TIMEOUT: u32 = 3000;
pub(crate) const REQUEST_TIMEOUT: u32 = 1500;
pub(crate) const REQUEST_WAIT: u32 = 4600;
/// How long giving the role back waits for the queue to drain.
pub(crate) const DRAIN_WAIT: u32 = 5000;

/// How a payload travels.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Routing {
    /// Answered at once by Hexway, then sent on and forgotten.
    Notice,
    /// Sent on, and Explorer's answer is the app's.
    Request,
    /// Answered by Hexway alone.
    Local,
}

/// How a payload of `kind` travels; one the tray does not know is passed on
/// as a notice, as Explorer would have had it.
pub(crate) fn routing(kind: Option<PayloadKind>) -> Routing {
    match kind {
        Some(PayloadKind::Icon) | None => Routing::Notice,
        Some(PayloadKind::Appbar) => Routing::Request,
        Some(PayloadKind::IconRect) => Routing::Local,
    }
}

/// One copy on its way.
#[derive(Debug, PartialEq, Eq)]
pub(crate) struct Forward<T> {
    pub(crate) request: bool,
    pub(crate) payload: T,
}

/// The copies waiting, in the order they go.
#[derive(Debug)]
pub(crate) struct ForwardQueue<T> {
    items: VecDeque<Forward<T>>,
    closed: bool,
    incomplete: bool,
}

impl<T> Default for ForwardQueue<T> {
    fn default() -> ForwardQueue<T> {
        ForwardQueue { items: VecDeque::new(), closed: false, incomplete: false }
    }
}

impl<T> ForwardQueue<T> {
    /// Queue a notice at the back. Returns whether it was taken; past the
    /// bound the oldest notice makes room.
    pub(crate) fn push_notice(&mut self, payload: T) -> bool {
        if self.closed {
            self.incomplete = true;
            return false;
        }
        if self.items.len() >= MOST_QUEUED {
            match self.items.iter().position(|item| !item.request) {
                Some(oldest) => {
                    self.items.remove(oldest);
                    self.incomplete = true;
                }
                None => {
                    self.incomplete = true;
                    return false;
                }
            }
        }
        self.items.push_back(Forward { request: false, payload });
        true
    }

    /// Queue a request ahead of every notice, after the requests already
    /// waiting. Returns whether it was taken.
    pub(crate) fn push_request(&mut self, payload: T) -> bool {
        if self.closed || self.items.len() >= MOST_QUEUED {
            return false;
        }
        let at = self.items.iter().take_while(|item| item.request).count();
        self.items.insert(at, Forward { request: true, payload });
        true
    }

    /// The next copy to send.
    pub(crate) fn pop(&mut self) -> Option<Forward<T>> {
        self.items.pop_front()
    }

    /// A copy did not land.
    pub(crate) fn note_failed(&mut self) {
        self.incomplete = true;
    }

    /// Take nothing more; what waits still goes.
    pub(crate) fn close(&mut self) {
        self.closed = true;
    }

    pub(crate) fn is_closed(&self) -> bool {
        self.closed
    }

    /// Closed with nothing left to send.
    pub(crate) fn is_drained(&self) -> bool {
        self.closed && self.items.is_empty()
    }

    /// Drop what still waits after the drain ran out of time.
    pub(crate) fn abandon(&mut self) {
        if !self.items.is_empty() {
            self.items.clear();
            self.incomplete = true;
        }
    }

    /// Whether any copy was dropped or did not land.
    pub(crate) fn incomplete(&self) -> bool {
        self.incomplete
    }

    #[cfg(test)]
    pub(crate) fn len(&self) -> usize {
        self.items.len()
    }
}
