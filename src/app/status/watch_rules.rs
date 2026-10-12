//! When a watched window has done what it was watched for. "Until it closes"
//! fires when the window is gone. "Until its title changes" fires on a new
//! title that then holds for three seconds, so a title counting up a
//! percentage fires when it stops and a browser flipping titles does not fire
//! on a blink; a title that comes back to the one watched from waits again.
//! A window that closes under a title watch fires as closed. A window gone
//! from the list, or listed again as new, is closed only when its handle
//! names no window of the same process any more: a tray app's hidden window
//! is still watched, and followed when it shows again. Watches live in
//! memory only, at most eight at a time.

// -- Std Imports --
use std::time::{Duration, Instant};

// -- Crate Imports --
use crate::platform::WindowOwner;

/// The most windows watched at once.
pub(in crate::app) const WATCH_LIMIT: usize = 8;
/// How long a new title must hold before it counts.
pub(in crate::app) const TITLE_HOLD: Duration = Duration::from_secs(3);

/// What a watch waits for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(in crate::app) enum WatchUntil {
    Closes,
    TitleChanges,
}

/// What a watched window did.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(in crate::app) enum WatchFired {
    /// Closed, this long after the watch began.
    Closed(Duration),
    /// Took this title and kept it.
    Retitled(String),
}

/// The watched window on the window list now.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(in crate::app) enum Listed<'a> {
    /// Listed as the window watched, with this title.
    Same(&'a str),
    /// Its handle is listed anew, under another generation, with this title.
    Replaced { generation: u32, title: &'a str },
    Absent,
}

/// How a watched window looks now.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(in crate::app) enum Seen<'a> {
    Titled(&'a str),
    /// Listed anew under this generation, still the same window.
    Rebound(u32, &'a str),
    /// Off the list, its handle still a window of the same process.
    Hidden,
    Gone,
}

/// One watch on one window.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(in crate::app) struct Watch {
    /// The window, by its handle bits, and the generation it had: a handle
    /// that came to name another window is a window that closed.
    pub(in crate::app) window: isize,
    pub(in crate::app) generation: u32,
    /// Who owned the window when the watch began.
    owner: Option<WindowOwner>,
    pub(in crate::app) until: WatchUntil,
    /// The window's title when the watch began: its name on the line.
    pub(in crate::app) name: String,
    pub(in crate::app) began: Instant,
    /// A new title and when it appeared, while it holds.
    pending: Option<(String, Instant)>,
}

impl Watch {
    pub(in crate::app) fn new(
        (window, generation, owner): (isize, u32, Option<WindowOwner>),
        until: WatchUntil,
        name: String,
        now: Instant,
    ) -> Watch {
        Watch {
            window,
            generation,
            owner,
            until,
            name,
            began: now,
            pending: None,
        }
    }

    /// How the window looks, given how it is `listed`; `owner_now` reads
    /// who owns its handle now, asked only for a window off the list or
    /// listed anew.
    pub(in crate::app) fn seen<'a>(
        &self,
        listed: Listed<'a>,
        owner_now: impl FnOnce() -> Option<WindowOwner>,
    ) -> Seen<'a> {
        match listed {
            Listed::Same(title) => Seen::Titled(title),
            Listed::Replaced { generation, title } => match owner_now() {
                Some(owner) if self.owner == Some(owner) => Seen::Rebound(generation, title),
                _ => Seen::Gone,
            },
            Listed::Absent => match owner_now() {
                Some(owner) if self.owner == Some(owner) => Seen::Hidden,
                _ => Seen::Gone,
            },
        }
    }

    /// Look at the window again, as it is `seen` now; a window listed anew
    /// is followed under its new generation.
    pub(in crate::app) fn observe(&mut self, seen: Seen<'_>, now: Instant) -> Option<WatchFired> {
        let title = match seen {
            Seen::Gone => return Some(WatchFired::Closed(now.saturating_duration_since(self.began))),
            Seen::Hidden => return None,
            Seen::Titled(title) => title,
            Seen::Rebound(generation, title) => {
                self.generation = generation;
                title
            }
        };
        if self.until == WatchUntil::Closes {
            return None;
        }
        if title == self.name {
            self.pending = None;
            return None;
        }
        match &self.pending {
            Some((pending, since)) if pending == title => {
                (now.saturating_duration_since(*since) >= TITLE_HOLD)
                    .then(|| WatchFired::Retitled(title.to_owned()))
            }
            _ => {
                self.pending = Some((title.to_owned(), now));
                None
            }
        }
    }

    /// When a new title will have held long enough, if one is pending.
    pub(in crate::app) fn deadline(&self) -> Option<Instant> {
        self.pending.as_ref().map(|(_, since)| *since + TITLE_HOLD)
    }
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::{Listed, Seen, TITLE_HOLD, Watch, WatchFired, WatchUntil};
    use crate::platform::WindowOwner;
    use std::time::{Duration, Instant};

    const OWNER: WindowOwner = WindowOwner {
        process_id: 40,
        process_start: 9,
    };

    fn watch(until: WatchUntil, name: &str, start: Instant) -> Watch {
        Watch::new((7, 1, Some(OWNER)), until, name.to_owned(), start)
    }

    #[test]
    fn a_close_watch_fires_only_when_the_window_is_gone() {
        let start = Instant::now();
        let mut watch = watch(WatchUntil::Closes, "cargo build", start);
        assert_eq!(watch.observe(Seen::Titled("cargo test"), start), None);
        let held = start + TITLE_HOLD + Duration::from_secs(1);
        assert_eq!(watch.observe(Seen::Titled("cargo test"), held), None, "a held title is not a close");
        assert_eq!(watch.deadline(), None);
        assert_eq!(watch.observe(Seen::Hidden, held), None, "hidden is not closed");
        let later = start + Duration::from_secs(182);
        assert_eq!(watch.observe(Seen::Gone, later), Some(WatchFired::Closed(Duration::from_secs(182))));
    }

    #[test]
    fn a_window_off_the_list_is_closed_only_when_its_handle_names_another() {
        let watch = watch(WatchUntil::TitleChanges, "cargo build", Instant::now());
        let unasked = || -> Option<WindowOwner> { panic!("a listed window needs no owner") };
        assert_eq!(watch.seen(Listed::Same("cargo build"), unasked), Seen::Titled("cargo build"));
        let anew = Listed::Replaced {
            generation: 2,
            title: "cargo build",
        };
        assert_eq!(watch.seen(anew, || Some(OWNER)), Seen::Rebound(2, "cargo build"));
        let other = WindowOwner {
            process_id: 41,
            ..OWNER
        };
        assert_eq!(watch.seen(anew, || Some(other)), Seen::Gone, "a recycled handle is a closed window");
        assert_eq!(watch.seen(Listed::Absent, || Some(OWNER)), Seen::Hidden);
        let recycled = WindowOwner {
            process_start: 10,
            ..OWNER
        };
        assert_eq!(watch.seen(Listed::Absent, || Some(recycled)), Seen::Gone);
        assert_eq!(watch.seen(Listed::Absent, || None), Seen::Gone);
    }

    #[test]
    fn a_title_fires_once_it_has_held_and_a_blink_never_does() {
        let start = Instant::now();
        let at = |seconds: u64| start + Duration::from_millis(seconds);
        let mut watch = watch(WatchUntil::TitleChanges, "Building 10%", start);
        assert_eq!(watch.observe(Seen::Titled("Building 50%"), at(1000)), None);
        assert_eq!(watch.deadline(), Some(at(1000) + TITLE_HOLD));
        assert_eq!(watch.observe(Seen::Titled("Building 90%"), at(2000)), None, "a new title waits again");
        assert_eq!(watch.observe(Seen::Titled("Building 10%"), at(3000)), None, "back: nothing pending");
        assert_eq!(watch.deadline(), None);
        assert_eq!(watch.observe(Seen::Titled("Done"), at(4000)), None);
        assert_eq!(watch.observe(Seen::Titled("Done"), at(6900)), None);
        let done = Some(WatchFired::Retitled("Done".to_owned()));
        assert_eq!(watch.observe(Seen::Titled("Done"), at(7000)), done);
        assert!(matches!(watch.observe(Seen::Gone, at(8000)), Some(WatchFired::Closed(_))));
    }

    #[test]
    fn a_window_hidden_and_shown_again_stays_watched_under_its_new_generation() {
        let start = Instant::now();
        let mut watch = watch(WatchUntil::Closes, "cargo build", start);
        assert_eq!(watch.observe(Seen::Hidden, start), None);
        let anew = watch.seen(
            Listed::Replaced {
                generation: 5,
                title: "cargo build",
            },
            || Some(OWNER),
        );
        assert_eq!(watch.observe(anew, start), None);
        assert_eq!(watch.generation, 5, "followed under the new generation");
        assert_eq!(watch.seen(Listed::Same("cargo build"), || None), Seen::Titled("cargo build"));
    }
}
