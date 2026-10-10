//! A window's presence: the opacity and offset of its root visual, which carry
//! everything the window shows, base and layers alike. Opening fades in and
//! slides from the bar's side; closing fades out; leaving fades out while it
//! slides away, the way a popped-out bar hides; hiding sets opacity 0 at
//! once, so a window shown again shows nothing until its next frame commits.

// -- Std Imports --
use std::time::Instant;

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

/// How a window arrives or leaves.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Presence {
    /// Invisible at once.
    Hidden,
    /// From where it is now to fully shown, sliding in from `offset` (DIPs).
    ShowFrom {
        offset: LogicalPoint,
        timing: Timing,
    },
    /// From where it is now to invisible.
    FadeOut(Timing),
    /// From where it rests to invisible, sliding toward `offset` (DIPs).
    LeaveTo {
        offset: LogicalPoint,
        timing: Timing,
    },
    /// Shown at once, at this opacity.
    Rest(f32),
}

/// The root visual's opacity and offset objects, and where each is going.
pub(super) struct PresenceObjects {
    effect: IDCompositionEffectGroup,
    translate: IDCompositionTranslateTransform,
    opacity: Tween,
    visible: bool,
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
        Ok(PresenceObjects {
            effect,
            translate,
            opacity: Tween::resting(opacity, Instant::now()),
            visible,
        })
    }

    /// Whether the window was last shown rather than hidden.
    pub(super) fn is_visible(&self) -> bool {
        self.visible
    }

    /// Move to `presence`; it lands with the next commit.
    pub(super) fn set(
        &mut self,
        device: &IDCompositionDevice,
        presence: Presence,
        dpi: u32,
        motion_scale: MotionScale,
    ) -> Result<(), Error> {
        let now = Instant::now();
        let current = self.opacity.value_at(now);
        let instant = Timing::new(0, Easing::Linear);
        let (start, target, offset, timing) = match presence {
            Presence::Hidden => (0.0, 0.0, LogicalPoint { x: 0.0, y: 0.0 }, instant),
            Presence::ShowFrom { offset, timing } | Presence::LeaveTo { offset, timing } => {
                let target = if matches!(presence, Presence::ShowFrom { .. }) {
                    1.0
                } else {
                    0.0
                };
                (current, target, offset, timing)
            }
            Presence::FadeOut(timing) => (current, 0.0, LogicalPoint { x: 0.0, y: 0.0 }, timing),
            Presence::Rest(opacity) => (opacity, opacity, LogicalPoint { x: 0.0, y: 0.0 }, instant),
        };
        let timing = motion_scale.apply(timing);
        let scale = DpiScale::from_dots_per_inch(dpi);
        let (offset_x, offset_y) = (
            scale.logical_to_physical(offset.x) as f32,
            scale.logical_to_physical(offset.y) as f32,
        );
        // Arriving slides from the offset to rest; leaving slides from rest to
        // the offset.
        let ((start_x, end_x), (start_y, end_y)) = if matches!(presence, Presence::LeaveTo { .. }) {
            ((0.0, offset_x), (0.0, offset_y))
        } else {
            ((offset_x, 0.0), (offset_y, 0.0))
        };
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
            if !matches!(presence, Presence::FadeOut(_)) {
                animate_property(
                    device,
                    start_x,
                    end_x,
                    timing,
                    |value| translate.SetOffsetX2(value),
                    |animation| translate.SetOffsetX(animation),
                )?;
                animate_property(
                    device,
                    start_y,
                    end_y,
                    timing,
                    |value| translate.SetOffsetY2(value),
                    |animation| translate.SetOffsetY(animation),
                )?;
            }
        }
        self.opacity = Tween {
            from: start,
            to: target,
            start: now,
            timing,
        };
        self.visible = target > 0.0;
        Ok(())
    }
}
