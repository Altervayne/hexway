//! Pass-through: everything the tray window receives also goes to
//! Explorer's own tray, so Explorer's stays complete, Windows keeps showing
//! the balloons as its own notifications, and giving the role back loses
//! nothing. The tray thread replies to the app first and queues a copy; a
//! forwarding thread of its own sends the copies on in order, each under a
//! bounded wait, so neither Explorer's time nor a hung Explorer ever lands on
//! an app's call. An icon message is a notice, sent and forgotten. An appbar
//! message is a request: its answer is Explorer's, so it goes ahead of the
//! notices and the tray thread waits for it, bounded; only the question of
//! which window hides on an edge is answered by Hexway and never forwarded
//! (`appbar_query`). A rect request is
//! answered from Hexway's own layout and never forwarded. An overlay or
//! progress call is a notice too, and only the newest per window and call
//! waits, so a progress flood never fills the queue. The queue is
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

/// One copy on its way. A badge notice carries its window and message: a
/// newer one for the same pair replaces it.
#[derive(Debug, PartialEq, Eq)]
pub(crate) struct Forward<T> {
    pub(crate) request: bool,
    pub(crate) key: Option<(isize, u32)>,
    pub(crate) payload: T,
}

/// What queueing a notice did: whether it was taken, and the oldest notice
/// it pushed out past the bound.
#[derive(Debug, PartialEq, Eq)]
pub(crate) struct Pushed<T> {
    pub(crate) taken: bool,
    pub(crate) evicted: Option<T>,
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
    /// Queue a notice at the back. Past the bound the oldest notice makes
    /// room and is handed back, so the caller can tell what was lost.
    pub(crate) fn push_notice(&mut self, payload: T) -> Pushed<T> {
        if self.closed {
            self.incomplete = true;
            return Pushed { taken: false, evicted: None };
        }
        let mut evicted = None;
        if self.items.len() >= MOST_QUEUED {
            self.incomplete = true;
            let Some(oldest) = self.items.iter().position(|item| !item.request) else {
                return Pushed { taken: false, evicted: None };
            };
            evicted = self.items.remove(oldest).map(|item| item.payload);
        }
        self.items.push_back(Forward { request: false, key: None, payload });
        Pushed { taken: true, evicted }
    }

    /// Queue a badge notice for `key`, its window and message, at the back,
    /// dropping the one still waiting for the same pair: only the newest
    /// matters, and keeping each pair's newest in order keeps the end state
    /// Explorer reaches. A closed queue takes nothing and leaves the miss to
    /// the caller, as does one full of requests.
    pub(crate) fn push_keyed_notice(&mut self, key: (isize, u32), payload: T) -> Pushed<T> {
        if self.closed {
            return Pushed { taken: false, evicted: None };
        }
        if let Some(waiting) = self.items.iter().position(|item| item.key == Some(key)) {
            self.items.remove(waiting);
        }
        let pushed = self.push_notice(payload);
        if let Some(last) = self.items.back_mut().filter(|_| pushed.taken) {
            last.key = Some(key);
        }
        pushed
    }

    /// Queue a request ahead of every notice, after the requests already
    /// waiting. Returns whether it was taken.
    pub(crate) fn push_request(&mut self, payload: T) -> bool {
        if self.closed || self.items.len() >= MOST_QUEUED {
            return false;
        }
        let at = self.items.iter().take_while(|item| item.request).count();
        self.items.insert(at, Forward { request: true, key: None, payload });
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

    /// Drop what still waits after the drain ran out of time, handing it
    /// back so its badge notices can be told apart.
    pub(crate) fn abandon(&mut self) -> Vec<T> {
        if !self.items.is_empty() {
            self.incomplete = true;
        }
        self.items.drain(..).map(|item| item.payload).collect()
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
