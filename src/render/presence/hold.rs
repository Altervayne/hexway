//! An arrival that waits for its window's glass: held where it starts from
//! the frame that places the glass until the first step after it, and only
//! then counted. What placing, drawing and showing the window took is no part
//! of it, for the glass is composed once the handler is over. And a window
//! without glass that is set by hand, beside one that has it.

// -- Std Imports --
use std::time::{Duration, Instant};

// -- Crate Imports --
use super::PresenceObjects;
use crate::render::Error;
use crate::render::surface::WindowSurface;

impl PresenceObjects {
    /// The instant the motion is read at: its start while it is held.
    pub(super) fn clock(&self, now: Instant) -> Instant {
        if self.held { self.opacity.start } else { now }
    }

    /// Hold an arrival where it starts until `begin`. Returns whether there is
    /// one to hold.
    fn hold(&mut self, now: Instant) -> bool {
        let timing = self.opacity.timing;
        let arrives = self.opacity.to > 0.0 && !(timing.delay + timing.duration).is_zero();
        if arrives {
            self.start_at(now);
            self.held = true;
        }
        arrives
    }

    /// The first step: a held arrival runs from `now`.
    pub(in crate::render) fn begin(&mut self, now: Instant) {
        if std::mem::take(&mut self.held) {
            self.start_at(now);
        }
    }

    fn start_at(&mut self, now: Instant) {
        for tween in [&mut self.opacity, &mut self.offset.0, &mut self.offset.1] {
            tween.start = now;
        }
    }

    /// What is left at `now` of the first `wait` of an arrival.
    fn wait_left(&self, now: Instant, wait: Duration) -> Duration {
        if self.opacity.to <= 0.0 {
            return Duration::ZERO;
        }
        let run = self.clock(now).saturating_duration_since(self.opacity.start);
        wait.saturating_sub(run).min(self.remaining(now))
    }
}

impl WindowSurface {
    /// The window's glass was placed for the first time: an arrival under way
    /// starts over, with the next step, and commits so. At rest nothing is
    /// held.
    pub fn hold_arrival(&mut self) -> Result<(), Error> {
        let now = Instant::now();
        if !self.presence.hold(now) {
            return Ok(());
        }
        if self.has_glass() { self.follow_presence()? } else { self.presence.place(now, self.dpi)? }
        self.commit()
    }

    /// Whether an arrival waits for its first step.
    pub fn arrival_is_held(&self) -> bool {
        self.presence.held
    }

    /// What is left at `now` of the first `wait` of the window's arrival over
    /// its glass: nothing at rest, or without glass.
    pub fn arrival_wait(&self, now: Instant, wait: Duration) -> Duration {
        if self.has_glass() { self.presence.wait_left(now, wait) } else { Duration::ZERO }
    }

    /// Set a window without glass where its motion is at `now`, in place of
    /// its compositor: for one that moves with a window that has it. Lands
    /// with the next commit, and `land_presence` has to end it.
    pub fn place_presence(&mut self, now: Instant) -> Result<(), Error> {
        self.presence.begin(now);
        self.presence.place(now, self.dpi)
    }

    /// Set the window where its motion was going. Lands with the next commit.
    pub fn land_presence(&mut self) -> Result<(), Error> {
        self.presence.land(self.dpi)
    }
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::super::{Presence, PresenceObjects};
    use crate::render::{Easing, LogicalPoint, MotionScale, RenderDevice, Timing};
    use std::time::{Duration, Instant};

    const WAIT: Duration = Duration::from_millis(34);

    fn ms(count: u64) -> Duration {
        Duration::from_millis(count)
    }

    fn shows_after(wait: u64) -> Presence {
        Presence::ShowFrom { offset: LogicalPoint { x: 0.0, y: 0.0 }, timing: Timing::new(1, Easing::Linear).after(wait) }
    }

    /// A hidden window's presence, and `set` on it by hand.
    fn arriving(presence: Presence) -> PresenceObjects {
        let device = RenderDevice::new().expect("a render device");
        let device = device.composition_device();
        // SAFETY: a visual of this thread's composition device, on no window.
        let root = unsafe { device.CreateVisual() }.expect("a visual");
        let mut objects = PresenceObjects::attach(device, &root, false).expect("a presence");
        objects.set(device, presence, 96, MotionScale::Reduced, true).expect("set");
        objects
    }

    #[test]
    fn an_opening_slower_than_the_wait_still_waits_all_of_it_from_its_first_step() {
        let mut objects = arriving(shows_after(34));
        let placed = Instant::now() + ms(400);
        assert_eq!(objects.at(placed, 96).0, 1.0, "drawing took all of the wait");
        assert!(objects.hold(placed));
        let stepped = placed + ms(300);
        assert_eq!((objects.at(stepped, 96).0, objects.remaining(stepped)), (0.0, ms(35)), "so did showing the window");
        objects.begin(stepped);
        assert_eq!(objects.at(stepped + ms(33), 96).0, 0.0);
        assert_eq!(objects.at(stepped + ms(35), 96).0, 1.0);
        objects.begin(stepped + ms(35));
        assert_eq!(objects.at(stepped + ms(35), 96).0, 1.0, "only the first step starts it");
    }

    #[test]
    fn a_content_swapped_within_the_wait_is_given_what_is_left_of_it() {
        let mut objects = arriving(shows_after(34));
        let begun = Instant::now();
        objects.hold(begun);
        assert_eq!(objects.wait_left(begun + ms(90), WAIT), WAIT, "not begun");
        objects.begin(begun);
        assert_eq!(objects.wait_left(begun + ms(20), WAIT), ms(14));
        assert_eq!(objects.wait_left(begun + ms(40), WAIT), Duration::ZERO);
        let fade = Presence::ShowFrom { offset: LogicalPoint { x: 0.0, y: 8.0 }, timing: Timing::new(200, Easing::Decelerate) };
        let objects = arriving(fade);
        assert_eq!(objects.wait_left(objects.opacity.start + ms(60), WAIT), Duration::ZERO, "its glass is there, and it may show");
    }

    #[test]
    fn what_rests_or_leaves_is_never_held() {
        for presence in [Presence::Rest(1.0), Presence::Hidden, Presence::FadeOut(Timing::new(120, Easing::Linear))] {
            let mut objects = arriving(presence);
            assert!(!objects.hold(Instant::now()) && !objects.held, "{presence:?}");
        }
    }
}
