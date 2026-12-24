//! A window's presence: the opacity and offset of its root visual, which carry
//! everything the window shows, base and layers alike. Opening fades in and
//! slides from the bar's side; closing fades out; leaving fades out while it
//! slides away, the way a popped-out bar hides; hiding sets opacity 0 at
//! once, so a window shown again shows nothing until its next frame commits.
//! Each motion starts where the window is now, its opacity and its offset
//! both, so one that turns back mid-way reverses from where the eye sees it.
//! Under reduced motion nothing travels; the fades keep their length.

// -- Std Imports --
use std::time::{Duration, Instant};

// -- Windows Imports --
use windows::Win32::Graphics::DirectComposition::{
    IDCompositionDevice, IDCompositionEffectGroup, IDCompositionTranslateTransform,
    IDCompositionVisual,
};

// -- Crate Imports --
use super::Error;
use super::geometry::{DpiScale, LogicalPoint};
use super::layers::{Easing, MotionScale, Timing, Tween, animate_property};
use super::render_context::draw_error;
use super::surface::WindowSurface;

/// How a window arrives or leaves.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Presence {
    /// Invisible at once.
    Hidden,
    /// From where it is now to fully shown, sliding in from `offset` (DIPs),
    /// or from where it is while it still shows.
    ShowFrom {
        offset: LogicalPoint,
        timing: Timing,
    },
    /// From where it is now to invisible.
    FadeOut(Timing),
    /// From where it is now to invisible, sliding toward `offset` (DIPs).
    LeaveTo {
        offset: LogicalPoint,
        timing: Timing,
    },
    /// Shown at once, at this opacity.
    Rest(f32),
}

/// One motion of a window's presence: its opacity and its offset (DIPs),
/// each from where it starts to where it ends, over `timing`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct PresencePlan {
    pub(super) opacity: (f32, f32),
    pub(super) offset: (LogicalPoint, LogicalPoint),
    pub(super) timing: Timing,
}

/// The motion to `presence` for a window at `current_opacity` and
/// `current_offset` (DIPs), under `motion_scale`.
pub(super) fn presence_plan(
    current_opacity: f32,
    current_offset: LogicalPoint,
    presence: Presence,
    motion_scale: MotionScale,
) -> PresencePlan {
    let rest = LogicalPoint { x: 0.0, y: 0.0 };
    let instant = Timing::new(0, Easing::Linear);
    let (opacity, offset, timing) = match presence {
        Presence::Hidden => ((0.0, 0.0), (rest, rest), instant),
        Presence::Rest(opacity) => ((opacity, opacity), (rest, rest), instant),
        // A window still showing turns back from where it is; a hidden one
        // slides in from the bar's side.
        Presence::ShowFrom { offset, timing } => {
            let from = if current_opacity > 0.0 { current_offset } else { motion_scale.travel(offset) };
            ((current_opacity, 1.0), (from, rest), timing)
        }
        Presence::FadeOut(timing) => ((current_opacity, 0.0), (current_offset, current_offset), timing),
        Presence::LeaveTo { offset, timing } => {
            ((current_opacity, 0.0), (current_offset, motion_scale.travel(offset)), timing)
        }
    };
    PresencePlan {
        opacity,
        offset,
        timing: motion_scale.apply(timing),
    }
}

/// `offset` (DIPs) in whole device pixels at `dpi`: the compositor samples a
/// surface at a fractional offset between pixels, which blurs its text.
pub(super) fn device_offset(offset: LogicalPoint, dpi: u32) -> (f32, f32) {
    let scale = DpiScale::from_dots_per_inch(dpi);
    (scale.logical_to_physical(offset.x) as f32, scale.logical_to_physical(offset.y) as f32)
}

/// The root visual's opacity and offset objects, and where each is going.
pub(super) struct PresenceObjects {
    effect: IDCompositionEffectGroup,
    translate: IDCompositionTranslateTransform,
    opacity: Tween,
    /// The offset, in DIPs, across and down.
    offset: (Tween, Tween),
    visible: bool,
}

/// Where a slide set by hand comes to rest, for whoever ends it without the
/// surface at hand.
pub(super) struct Landing {
    device: IDCompositionDevice,
    effect: IDCompositionEffectGroup,
    translate: IDCompositionTranslateTransform,
    rest: (f32, (f32, f32)),
}

impl Landing {
    /// The opacity, and the offset in device pixels.
    pub(super) fn rest(&self) -> (f32, (f32, f32)) {
        self.rest
    }

    /// Set the content there and commit. On a lost device nothing is set, and
    /// nothing shows.
    pub(super) fn land(&self) {
        let _ = set_stand(&self.effect, &self.translate, self.rest);
        // SAFETY: a commit on this thread's composition device.
        let _ = unsafe { self.device.Commit() };
    }
}

fn set_stand(
    effect: &IDCompositionEffectGroup,
    translate: &IDCompositionTranslateTransform,
    (opacity, (across, down)): (f32, (f32, f32)),
) -> Result<(), Error> {
    // SAFETY: setters on live objects of this thread's composition device.
    unsafe {
        effect.SetOpacity2(opacity).map_err(draw_error)?;
        translate.SetOffsetX2(across).map_err(draw_error)?;
        translate.SetOffsetY2(down).map_err(draw_error)
    }
}

impl PresenceObjects {
    /// Wire an opacity and an offset onto `root`, shown or hidden.
    pub(super) fn attach(
        device: &IDCompositionDevice,
        root: &IDCompositionVisual,
        visible: bool,
    ) -> Result<PresenceObjects, Error> {
        let opacity = if visible { 1.0 } else { 0.0 };
        // SAFETY: fresh objects of this thread's composition device, set on a
        // live visual.
        let (effect, translate) = unsafe {
            let effect = device.CreateEffectGroup().map_err(draw_error)?;
            let translate = device.CreateTranslateTransform().map_err(draw_error)?;
            effect.SetOpacity2(opacity).map_err(draw_error)?;
            root.SetEffect(&effect).map_err(draw_error)?;
            root.SetTransform(&translate).map_err(draw_error)?;
            (effect, translate)
        };
        let now = Instant::now();
        Ok(PresenceObjects {
            effect,
            translate,
            opacity: Tween::resting(opacity, now),
            offset: (Tween::resting(0.0, now), Tween::resting(0.0, now)),
            visible,
        })
    }

    /// Whether the window was last shown rather than hidden.
    pub(super) fn is_visible(&self) -> bool {
        self.visible
    }

    /// Move to `presence`; it lands with the next commit. The compositor
    /// plays the motion, or nothing does when it goes `by_hand`: `place` then
    /// sets each of its frames.
    pub(super) fn set(
        &mut self,
        device: &IDCompositionDevice,
        presence: Presence,
        dpi: u32,
        motion_scale: MotionScale,
        by_hand: bool,
    ) -> Result<(), Error> {
        let now = Instant::now();
        let current = LogicalPoint { x: self.offset.0.value_at(now), y: self.offset.1.value_at(now) };
        let plan = presence_plan(self.opacity.value_at(now), current, presence, motion_scale);
        if !by_hand {
            self.play(device, &plan, dpi)?;
        }
        let timing = plan.timing;
        let tween = |(from, to): (f32, f32)| Tween { from, to, start: now, timing };
        let (from, to) = plan.offset;
        self.opacity = tween(plan.opacity);
        self.offset = (tween((from.x, to.x)), tween((from.y, to.y)));
        self.visible = plan.opacity.1 > 0.0;
        Ok(())
    }

    /// Have the compositor play `plan`.
    fn play(&self, device: &IDCompositionDevice, plan: &PresencePlan, dpi: u32) -> Result<(), Error> {
        let ((start, target), (from, to), timing) = (plan.opacity, plan.offset, plan.timing);
        let (from, to) = (device_offset(from, dpi), device_offset(to, dpi));
        let effect = &self.effect;
        let translate = &self.translate;
        // SAFETY: setters on live objects of this thread's composition device.
        unsafe {
            animate_property(
                device,
                start,
                target,
                timing,
                |value| effect.SetOpacity2(value),
                |animation| effect.SetOpacity(animation),
            )?;
            animate_property(
                device,
                from.0,
                to.0,
                timing,
                |value| translate.SetOffsetX2(value),
                |animation| translate.SetOffsetX(animation),
            )?;
            animate_property(
                device,
                from.1,
                to.1,
                timing,
                |value| translate.SetOffsetY2(value),
                |animation| translate.SetOffsetY(animation),
            )
        }
    }

    /// The opacity at `now`, and the offset in whole device pixels at `dpi`.
    pub(super) fn at(&self, now: Instant, dpi: u32) -> (f32, (f32, f32)) {
        let offset = LogicalPoint { x: self.offset.0.value_at(now), y: self.offset.1.value_at(now) };
        (self.opacity.value_at(now), device_offset(offset, dpi))
    }

    /// Set the opacity and the offset as they are at `now`, in place of
    /// whatever the compositor was playing.
    pub(super) fn place(&self, now: Instant, dpi: u32) -> Result<(), Error> {
        set_stand(&self.effect, &self.translate, self.at(now, dpi))
    }

    /// Where the motion under way ends, as `at` gives it.
    pub(super) fn rest(&self, dpi: u32) -> (f32, (f32, f32)) {
        (self.opacity.to, device_offset(LogicalPoint { x: self.offset.0.to, y: self.offset.1.to }, dpi))
    }

    pub(super) fn landing(&self, device: &IDCompositionDevice, dpi: u32) -> Landing {
        let (device, effect, translate) = (device.clone(), self.effect.clone(), self.translate.clone());
        Landing { device, effect, translate, rest: self.rest(dpi) }
    }

    /// End the motion under way where it was going, set as `place` does.
    pub(super) fn land(&mut self, dpi: u32) -> Result<(), Error> {
        let now = Instant::now();
        self.opacity = Tween::resting(self.opacity.to, now);
        self.offset = (Tween::resting(self.offset.0.to, now), Tween::resting(self.offset.1.to, now));
        self.place(now, dpi)
    }

    /// How long the motion under way still runs after `now`.
    pub(super) fn remaining(&self, now: Instant) -> Duration {
        self.opacity.remaining(now)
    }
}

impl WindowSurface {
    /// Set how the window arrives or leaves; it lands with the next commit.
    /// With glass under it, `step_presence` plays the motion.
    pub fn set_presence(&mut self, presence: Presence, motion_scale: MotionScale) -> Result<(), Error> {
        let was_visible = self.presence.is_visible();
        self.forget_lost_glass()?;
        let by_hand = self.has_glass();
        self.presence
            .set(&self.composition_device, presence, self.dpi, motion_scale, by_hand)?;
        if by_hand {
            self.follow_presence()?;
        }
        if !was_visible && self.presence.is_visible() {
            self.crossfade.opened();
        }
        Ok(())
    }

    /// How long the window's arrival or leaving still runs after `now`.
    pub fn presence_remaining(&self, now: Instant) -> Duration {
        self.presence.remaining(now)
    }
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::{Presence, PresenceObjects, device_offset, presence_plan};
    use crate::render::{Easing, LogicalPoint, MotionScale, RenderDevice, Timing};
    use std::time::{Duration, Instant};

    #[test]
    fn a_motion_by_hand_is_the_one_the_compositor_would_play_and_lands_where_it_was_going() {
        let device = RenderDevice::new().expect("a render device");
        let device = device.composition_device();
        // SAFETY: a visual of this thread's composition device, on no window.
        let root = unsafe { device.CreateVisual() }.expect("a visual");
        let motion = |by_hand| {
            let mut presence = PresenceObjects::attach(device, &root, true).expect("a presence");
            presence.set(device, leave(), 144, MotionScale::Full, by_hand).expect("leaving");
            presence
        };
        let (mut by_hand, played) = (motion(true), motion(false));
        assert!(!by_hand.is_visible() && !played.is_visible());
        let begun = Instant::now();
        assert!(by_hand.remaining(begun) > Duration::ZERO, "it still has to be stepped");
        let half = by_hand.at(begun + EXIT.duration / 2, 144);
        assert!(half.0 > 0.0 && half.0 < 1.0 && half.1.1.fract() == 0.0, "{half:?}");
        for presence in [&by_hand, &played] {
            assert_eq!(presence.at(begun + EXIT.duration, 144), (0.0, (0.0, 6.0)), "4 DIPs at 150%");
        }
        by_hand.land(144).expect("landed");
        let now = Instant::now();
        assert_eq!((by_hand.at(now, 144), by_hand.remaining(now)), ((0.0, (0.0, 6.0)), Duration::ZERO));
    }

    #[test]
    fn every_offset_is_whole_device_pixels_and_every_arrival_rests_at_zero_and_full_opacity() {
        // Mid-motion offsets a reverse may start from, at 100, 125, 150 and 175%.
        let starts = [0.0, 4.0, 8.0, 3.3, 7.77, -2.6, 0.000_001];
        for dpi in [96, 120, 144, 168] {
            for start in starts {
                let current = LogicalPoint { x: start, y: start / 2.0 };
                let (x, y) = device_offset(current, dpi);
                assert!(x.fract() == 0.0 && y.fract() == 0.0, "{dpi}: {start}");
                for presence in [show(), Presence::Rest(1.0)] {
                    let plan = presence_plan(0.5, current, presence, MotionScale::Full);
                    assert_eq!(device_offset(plan.offset.1, dpi), (0.0, 0.0), "{dpi}: rests at zero");
                    assert_eq!(plan.opacity.1, 1.0, "{dpi}: and fully shown");
                }
            }
        }
    }

    const REST: LogicalPoint = LogicalPoint { x: 0.0, y: 0.0 };
    const FROM_BAR: LogicalPoint = LogicalPoint { x: 0.0, y: 8.0 };
    const BACK: LogicalPoint = LogicalPoint { x: 0.0, y: 4.0 };
    const ENTER: Timing = Timing::new(200, Easing::Decelerate);
    const EXIT: Timing = Timing::new(120, Easing::Accelerate);

    fn show() -> Presence {
        Presence::ShowFrom { offset: FROM_BAR, timing: ENTER }
    }

    fn leave() -> Presence {
        Presence::LeaveTo { offset: BACK, timing: EXIT }
    }

    #[test]
    fn an_entry_slides_in_from_the_bar_and_an_exit_settles_back_toward_it() {
        let enter = presence_plan(0.0, REST, show(), MotionScale::Full);
        assert_eq!((enter.opacity, enter.offset, enter.timing), ((0.0, 1.0), (FROM_BAR, REST), ENTER));
        let exit = presence_plan(1.0, REST, leave(), MotionScale::Full);
        assert_eq!((exit.opacity, exit.offset, exit.timing), ((1.0, 0.0), (REST, BACK), EXIT));
    }

    #[test]
    fn a_reopen_mid_exit_turns_back_from_the_opacity_and_offset_it_has() {
        let midway = LogicalPoint { x: 0.0, y: 2.5 };
        let reverse = presence_plan(0.4, midway, show(), MotionScale::Full);
        assert_eq!(reverse.opacity, (0.4, 1.0));
        assert_eq!(reverse.offset, (midway, REST), "never a jump to the bar's side");
        let again = presence_plan(0.7, LogicalPoint { x: 0.0, y: 5.0 }, leave(), MotionScale::Full);
        assert_eq!((again.opacity.0, again.offset.0.y), (0.7, 5.0), "an exit mid-entry leaves from where it is");
    }

    #[test]
    fn off_lands_at_once_and_reduced_keeps_the_fade_and_moves_nothing() {
        let off = presence_plan(1.0, REST, leave(), MotionScale::Off);
        assert!(off.timing.duration.is_zero() && off.opacity.1 == 0.0);
        let reduced = presence_plan(0.0, REST, show(), MotionScale::Reduced);
        assert_eq!((reduced.offset, reduced.timing), ((REST, REST), ENTER), "a fade at its full length");
        let leaving = presence_plan(1.0, REST, leave(), MotionScale::Reduced);
        assert_eq!((leaving.offset, leaving.timing), ((REST, REST), EXIT));
    }

    #[test]
    fn rest_and_hidden_land_at_once_in_place() {
        let rest = presence_plan(0.3, BACK, Presence::Rest(1.0), MotionScale::Full);
        assert_eq!((rest.opacity, rest.offset), ((1.0, 1.0), (REST, REST)));
        assert!(rest.timing.duration.is_zero());
        let hidden = presence_plan(0.8, BACK, Presence::Hidden, MotionScale::Full);
        assert_eq!((hidden.opacity, hidden.offset), ((0.0, 0.0), (REST, REST)));
        assert!(hidden.timing.duration.is_zero());
        let fade = presence_plan(0.6, BACK, Presence::FadeOut(EXIT), MotionScale::Full);
        assert_eq!((fade.opacity, fade.offset), ((0.6, 0.0), (BACK, BACK)), "a fade holds its place");
    }
}
