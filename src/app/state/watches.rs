//! Watch: a window marked from its menu (`watch_menu`) says when it closes
//! or when its title changes and holds. A window gone from the list is
//! closed only once its handle names no window of the same process, so a
//! hidden window is still watched. When a watch fires, the window's button
//! takes the attention treatment and the run chip shows one line, never with
//! the focus and never with a sound; a window whose title changed is one
//! Switch to away from that line, and one gone since says so. Watches live
//! in memory only, eight at most, and end when they fire.

// -- Std Imports --
use std::time::{Duration, Instant};

// -- Crate Imports --
use super::AppState;
use super::timers::WATCH_TIMER;
use crate::app::quiet::LineKind;
use crate::app::status::{Listed, WATCH_LIMIT, Watch, WatchFired, WatchUntil};
use crate::app::windows::grouping::ListSlot;
use crate::locale::{TemplateKey, TextKey};
use crate::platform::window_owner;
use crate::ui::LineOffer;
use crate::ui::copy::Phrase;

const FIRED_CLOSED: TemplateKey<2> = TemplateKey::new("watch.fired_closed", ["name", "duration"]);
const FIRED_TITLE: TemplateKey<2> = TemplateKey::new("watch.fired_title", ["name", "title"]);
const LIMIT: TextKey = TextKey::new("watch.limit");
const GONE: TextKey = TextKey::new("watch.gone");
const SECONDS: TemplateKey<1> = TemplateKey::new("watch.duration_seconds", ["seconds"]);
const MINUTES: TemplateKey<2> = TemplateKey::new("watch.duration_minutes", ["minutes", "seconds"]);
const HOURS: TemplateKey<2> = TemplateKey::new("watch.duration_hours", ["hours", "minutes"]);

/// How long a watch's line stays on the run chip.
const LINE_SHOWN_FOR: Duration = Duration::from_secs(8);

/// A length of time as a watch's line says it: "42 s", "3 min 2 s", "1 h 5 min".
fn duration_phrase(elapsed: Duration) -> Phrase {
    let seconds = elapsed.as_secs();
    let (hours, minutes) = (seconds / 3600, seconds / 60 % 60);
    match (hours, minutes) {
        (0, 0) => Phrase::new(SECONDS).with("seconds", seconds.to_string()),
        (0, _) => Phrase::new(MINUTES)
            .with("minutes", minutes.to_string())
            .with("seconds", (seconds % 60).to_string()),
        _ => Phrase::new(HOURS)
            .with("hours", hours.to_string())
            .with("minutes", minutes.to_string()),
    }
}

/// A fired watch's line, and the window its Switch to brings forward: one
/// whose title changed; one that closed has none.
fn fired_line(bits: isize, name: String, event: WatchFired) -> (Phrase, Option<isize>) {
    match event {
        WatchFired::Closed(elapsed) => {
            (Phrase::new(FIRED_CLOSED).with("name", name).with_phrase("duration", duration_phrase(elapsed)), None)
        }
        WatchFired::Retitled(title) => (Phrase::new(FIRED_TITLE).with("name", name).with("title", title), Some(bits)),
    }
}

impl AppState {
    /// Whether the window `bits` is watched.
    pub(super) fn is_watched(&self, bits: isize) -> bool {
        self.watches.iter().any(|watch| watch.window == bits)
    }

    /// Watch the slot's window `bits` until it closes or its title changes.
    pub(super) fn start_watch(&mut self, slot: &ListSlot, bits: isize, until: WatchUntil) {
        let Some(entry) = self.windows.model.entry(bits).filter(|_| slot.windows.contains(&bits)) else {
            return;
        };
        if self.watches.len() >= WATCH_LIMIT && !self.is_watched(bits) {
            self.say_watch_line(Phrase::new(LIMIT), None);
            return;
        }
        let name = entry.reading.title.clone();
        let window = (bits, entry.generation, window_owner(bits));
        let watch = Watch::new(window, until, name, Instant::now());
        self.watches.retain(|held| held.window != bits);
        self.watches.push(watch);
        self.sync_run_chip();
        self.refresh_window_lists();
    }

    /// Stop watching the window `bits`.
    pub(super) fn stop_watch(&mut self, bits: isize) {
        self.watches.retain(|watch| watch.window != bits);
        self.sync_run_chip();
        self.refresh_window_lists();
    }

    /// Look at every watched window again; fire the watches whose window did
    /// what they waited for, and wake for the next title that must hold.
    pub(super) fn check_watches(&mut self) {
        if self.watches.is_empty() {
            return;
        }
        let now = Instant::now();
        let mut fired = Vec::new();
        let model = &self.windows.model;
        self.watches.retain_mut(|watch| {
            let entry = model.entry(watch.window).map(|entry| (entry.generation, entry.reading.title.clone()));
            let listed = match &entry {
                Some((generation, title)) if *generation == watch.generation => Listed::Same(title),
                Some((generation, title)) => Listed::Replaced {
                    generation: *generation,
                    title,
                },
                None => Listed::Absent,
            };
            let seen = watch.seen(listed, || window_owner(watch.window));
            match watch.observe(seen, now) {
                Some(event) => {
                    fired.push((watch.window, watch.name.clone(), event));
                    false
                }
                None => true,
            }
        });
        let host = self.host.handle();
        match self.watches.iter().filter_map(Watch::deadline).min() {
            Some(deadline) => {
                let wait = deadline.saturating_duration_since(now) + Duration::from_millis(16);
                let _ = host.start_interval_timer(WATCH_TIMER, wait);
            }
            None => host.stop_timer(WATCH_TIMER),
        }
        let refresh = !fired.is_empty();
        for (bits, name, event) in fired {
            if matches!(event, WatchFired::Retitled(_)) {
                self.windows.model.flashed(bits);
            }
            let (line, window) = fired_line(bits, name, event);
            self.say_watch_line(line, window);
        }
        if refresh {
            self.sync_bar_chips();
            self.refresh_window_lists();
        }
    }

    /// A title waiting to hold may have held.
    pub(super) fn on_watch_timer(&mut self) {
        self.host.handle().stop_timer(WATCH_TIMER);
        self.check_watches();
    }

    /// One line on the run chip, while no run shows, offering Switch to
    /// for a `window` still open; Quiet mode and Focus hold it until they
    /// end, without the offer.
    fn say_watch_line(&mut self, line: Phrase, window: Option<isize>) {
        let offer = window.map(|_| LineOffer::SwitchTo);
        if self.say_line(LineKind::Watch, line, offer, LINE_SHOWN_FOR) {
            self.runs.switch_to = window;
        }
    }

    /// The watch line's Switch to: the window comes forward, or the chip
    /// says it is gone.
    pub(super) fn switch_to_watched(&mut self) {
        let window = self.runs.switch_to.take();
        self.runs.runner.close();
        self.after_runner_input(Vec::new());
        match window.filter(|bits| self.windows.model.entry(*bits).is_some()) {
            Some(bits) => self.activate_window(bits, None),
            None => self.say_watch_line(Phrase::new(GONE), None),
        }
    }
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::{duration_phrase, fired_line};
    use crate::app::status::WatchFired;
    use crate::locale::Catalog;
    use std::time::Duration;

    #[test]
    fn a_watch_says_how_long_in_its_largest_two_units() {
        let english = Catalog::english();
        let said = |seconds| duration_phrase(Duration::from_secs(seconds)).render(english);
        assert_eq!(said(42), "42 s");
        assert_eq!(said(182), "3 min 2 s");
        assert_eq!(said(3900), "1 h 5 min");
    }

    #[test]
    fn only_a_retitled_window_is_offered_to_switch_to() {
        let english = Catalog::english();
        let (line, window) = fired_line(42, "cargo".to_owned(), WatchFired::Retitled("done".to_owned()));
        assert_eq!(window, Some(42));
        assert_eq!(line.render(english), "\"cargo\" is now \"done\".");
        let (line, window) = fired_line(42, "cargo".to_owned(), WatchFired::Closed(Duration::from_secs(5)));
        assert_eq!(window, None, "a closed window cannot come forward");
        assert!(line.render(english).contains("5 s"));
    }
}
