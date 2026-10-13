//! Hexway's own banners for apps' balloons, the fallback for when passing
//! the tray's messages on to Explorer is down: Windows turns a balloon into
//! its own notification whenever it hears of it, so Hexway shows one only
//! when the balloon's own message did not reach Windows, or never left by
//! the last look. Quiet mode, Focus and a fullscreen window
//! hold a balloon back: no banner shows, and its icon's dot stays. Up to
//! three show, the newest nearest the bar; a newer balloon from the same
//! icon takes its banner's place, and a fourth sends the oldest away. Each
//! stays as long as Windows keeps a notification up, paused while the
//! pointer is over it and given its whole time again once the pointer
//! leaves.

// -- Std Imports --
use std::time::Duration;

/// The most banners up at once.
pub(crate) const MOST_BANNERS: usize = 3;

/// What becomes of a balloon an app just showed.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum BalloonFate {
    /// Its message has not been passed on yet: look again.
    Wait,
    /// Passing it on reached Windows: Windows shows it.
    Windows,
    /// Passing it on is down: Hexway shows its banner.
    Banner,
    /// Quiet mode, Focus or a fullscreen window holds it: its dot stays.
    Held,
}

/// The fate of a new balloon whose own message `landed` at Explorer's tray
/// or not, `None` while it has not been sent, at the `last` look or an
/// earlier one, with something holding it back or not.
pub(crate) fn balloon_fate(landed: Option<bool>, last: bool, held: bool) -> BalloonFate {
    match (landed, last, held) {
        (Some(true), ..) => BalloonFate::Windows,
        (None, false, _) => BalloonFate::Wait,
        (_, _, true) => BalloonFate::Held,
        (_, _, false) => BalloonFate::Banner,
    }
}

/// Whether an icon's balloon `serial` still wants its unread dot: newer than
/// the newest balloon seen when the hidden icons last opened, and its banner
/// not answered. Answering one banner clears that icon's dot alone.
pub(crate) fn balloon_unread(serial: u64, seen: u64, answered: &[u64]) -> bool {
    serial > seen && !answered.contains(&serial)
}

/// One banner up: its icon, the balloon it shows, and when it goes, `None`
/// while the pointer is over it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Banner {
    pub(crate) icon: u64,
    pub(crate) serial: u64,
    until: Option<Duration>,
}

/// The banners up, the oldest first.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) struct BannerStack {
    banners: Vec<Banner>,
}

impl BannerStack {
    /// Show `icon`'s balloon `serial` from `now` for `shown_for`, in place of
    /// that icon's banner. Returns the banner sent away for room, as its
    /// icon and balloon, so its app hears it timed out.
    pub(crate) fn push(&mut self, (icon, serial): (u64, u64), now: Duration, shown_for: Duration) -> Option<(u64, u64)> {
        self.banners.retain(|banner| banner.icon != icon);
        let gone = (self.banners.len() >= MOST_BANNERS).then(|| self.banners.remove(0));
        self.banners.push(Banner { icon, serial, until: Some(now + shown_for) });
        gone.map(|banner| (banner.icon, banner.serial))
    }

    /// The pointer is over `icon`'s banner, or none, at `now`: that one
    /// waits; one it left has its whole `shown_for` again.
    pub(crate) fn hover(&mut self, icon: Option<u64>, now: Duration, shown_for: Duration) {
        for banner in &mut self.banners {
            banner.until = match (Some(banner.icon) == icon, banner.until) {
                (true, _) => None,
                (false, None) => Some(now + shown_for),
                (false, until) => until,
            };
        }
    }

    /// Take the banners whose time ran out by `now`, oldest first.
    pub(crate) fn expire(&mut self, now: Duration) -> Vec<(u64, u64)> {
        let (gone, kept): (Vec<Banner>, Vec<Banner>) =
            self.banners.iter().partition(|banner| banner.until.is_some_and(|until| until <= now));
        self.banners = kept;
        gone.into_iter().map(|banner| (banner.icon, banner.serial)).collect()
    }

    /// Take `icon`'s banner: it was clicked or closed.
    pub(crate) fn take(&mut self, icon: u64) -> Option<(u64, u64)> {
        let at = self.banners.iter().position(|banner| banner.icon == icon)?;
        let banner = self.banners.remove(at);
        Some((banner.icon, banner.serial))
    }

    /// When the next banner goes, while one runs.
    pub(crate) fn next_end(&self) -> Option<Duration> {
        self.banners.iter().filter_map(|banner| banner.until).min()
    }

    /// The banners up, the oldest first.
    pub(crate) fn shown(&self) -> &[Banner] {
        &self.banners
    }
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::{BalloonFate, BannerStack, MOST_BANNERS, balloon_fate, balloon_unread};
    use std::time::Duration;

    const SHOWN_FOR: Duration = Duration::from_secs(5);

    fn at(seconds: u64) -> Duration {
        Duration::from_secs(seconds)
    }

    #[test]
    fn hexway_shows_a_banner_only_when_the_balloon_s_own_message_missed_windows() {
        assert_eq!(balloon_fate(Some(true), false, false), BalloonFate::Windows, "Windows shows it");
        assert_eq!(balloon_fate(Some(true), true, true), BalloonFate::Windows, "Windows' own quiet hours are its own");
        assert_eq!(balloon_fate(Some(false), false, false), BalloonFate::Banner, "its own message missed");
        assert_eq!(balloon_fate(Some(false), false, true), BalloonFate::Held, "Quiet mode, Focus or fullscreen: the dot stays");
        assert_eq!(balloon_fate(None, false, false), BalloonFate::Wait, "not sent yet");
        assert_eq!(balloon_fate(None, true, false), BalloonFate::Banner, "never sent by the last look");
        assert_eq!(balloon_fate(None, true, true), BalloonFate::Held);
    }

    #[test]
    fn answering_a_banner_clears_its_icons_dot_and_no_other() {
        assert!(balloon_unread(7, 5, &[]));
        assert!(!balloon_unread(5, 5, &[]), "seen when the hidden icons opened");
        assert!(!balloon_unread(7, 5, &[7]), "its banner was answered");
        assert!(balloon_unread(8, 5, &[7]), "another icon's balloon keeps its dot");
    }

    #[test]
    fn a_newer_balloon_from_the_same_icon_takes_its_banners_place() {
        let mut stack = BannerStack::default();
        assert_eq!(stack.push((7, 1), at(0), SHOWN_FOR), None);
        assert_eq!(stack.push((8, 2), at(1), SHOWN_FOR), None);
        assert_eq!(stack.push((7, 3), at(2), SHOWN_FOR), None, "replaced, not sent away");
        let shown: Vec<(u64, u64)> = stack.shown().iter().map(|banner| (banner.icon, banner.serial)).collect();
        assert_eq!(shown, [(8, 2), (7, 3)], "the newest last, nearest the bar");
    }

    #[test]
    fn a_fourth_banner_sends_the_oldest_away() {
        let mut stack = BannerStack::default();
        for icon in 1..=MOST_BANNERS as u64 {
            assert_eq!(stack.push((icon, icon * 10), at(icon), SHOWN_FOR), None);
        }
        assert_eq!(stack.push((9, 90), at(4), SHOWN_FOR), Some((1, 10)));
        assert_eq!(stack.shown().len(), MOST_BANNERS);
    }

    #[test]
    fn a_banner_goes_when_its_time_runs_out_and_waits_while_hovered() {
        let mut stack = BannerStack::default();
        stack.push((1, 1), at(0), SHOWN_FOR);
        stack.push((2, 2), at(1), SHOWN_FOR);
        assert_eq!(stack.next_end(), Some(at(5)));
        stack.hover(Some(1), at(3), SHOWN_FOR);
        assert!(stack.expire(at(5)).is_empty(), "the hovered one waits");
        assert_eq!(stack.expire(at(6)), [(2, 2)]);
        assert_eq!(stack.next_end(), None, "nothing runs while it is hovered");
        stack.hover(None, at(20), SHOWN_FOR);
        assert_eq!(stack.next_end(), Some(at(25)), "its whole time again once left");
        assert!(stack.expire(at(24)).is_empty());
        assert_eq!(stack.expire(at(25)), [(1, 1)]);
    }

    #[test]
    fn a_banner_clicked_or_closed_is_taken_alone() {
        let mut stack = BannerStack::default();
        stack.push((1, 1), at(0), SHOWN_FOR);
        stack.push((2, 2), at(0), SHOWN_FOR);
        assert_eq!(stack.take(1), Some((1, 1)));
        assert_eq!(stack.take(1), None);
        assert_eq!(stack.shown().len(), 1);
    }
}
