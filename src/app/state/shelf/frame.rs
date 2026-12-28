//! A frame of the notch, on glass when it may have it, and the bar's ground
//! that goes with it: the bar gives its own up once the notch has drawn one,
//! in the same handler, and takes it back where that fails.

// -- Std Imports --
use std::time::Instant;

// -- Crate Imports --
use super::super::AppState;
use super::LentGround;
use crate::platform::{ScreenRectangle, TimerId, WindowHandle};
use crate::render::{Color, DpiScale, GlassState, LogicalRect};
use crate::ui::NotchFrame;

/// The notch's next frame where no composed frame asks for one, or the end of
/// the pointer's rest on it.
const NOTCH_TIMER: TimerId = TimerId(86);

/// What the bar stands on after a frame of the notch, `drawn` or not, on glass
/// or `waiting` for it, `lent` being what it stood on. A bar on its own ground
/// keeps that until the glass under both shows.
pub(super) fn ground_after(drawn: bool, (on_glass, waiting): (bool, bool), lent: Option<LentGround>) -> Option<LentGround> {
    match (drawn, on_glass) {
        (false, _) => None,
        (true, true) => Some(LentGround::Glass),
        (true, false) if waiting && lent.is_none() => None,
        (true, false) => Some(LentGround::Solid),
    }
}

/// `parts`, each on whole pixels already, in the window's own.
pub(super) fn in_pixels(parts: &[LogicalRect], dpi: u32) -> Vec<ScreenRectangle> {
    let scale = DpiScale::from_dots_per_inch(dpi);
    let pixels = |length| scale.logical_to_physical(length);
    let part = |part: &LogicalRect| ScreenRectangle { left: pixels(part.left), top: pixels(part.top), right: pixels(part.right), bottom: pixels(part.bottom) };
    parts.iter().map(part).collect()
}

impl AppState {
    pub(in crate::app::state) fn notch_may_have_glass(&self) -> bool {
        self.glass.state == Some(GlassState::Glass) && self.settings.bar_glass.is_some()
    }

    /// Draw the notch where it has got to by now, and see to what comes next.
    pub(in crate::app::state) fn draw_notch_now(&mut self) {
        if self.render_device_lost {
            return;
        }
        let may = self.notch_may_have_glass();
        let look = self.settings.bar_glass.clone().filter(|_| may);
        let stood = !self.glass.studio.has_failed();
        let palette = self.settings.bar_palette;
        let Some(instance) = self.shelf.notch.as_mut() else {
            return;
        };
        let bar = self.bars.iter().find(|bar| bar.handle == instance.bar);
        let lent = bar.and_then(|bar| bar.lent);
        instance.tint = look.as_deref().zip(bar).map(|(look, bar)| bar.bar.glass_tint(look)).unwrap_or_default();
        instance.notch.follow_motion(self.motion_scale);
        instance.notch.step(Instant::now());
        let fitted = instance.fit_window();
        let (notch, tint) = (&instance.notch, instance.tint.as_slice());
        let frame = |on: bool| NotchFrame { palette: &palette, glass: look.as_deref().filter(|_| on), tint };
        let studio = look.is_some().then_some(&self.glass.studio);
        let drawn = instance.glass.draw(&mut instance.surface, studio, |surface, on| {
            let frame = frame(on);
            surface.draw(&self.render_device, Color::TRANSPARENT, |context| notch.draw(context, &frame))?;
            Ok(notch.glass_plate(&frame))
        });
        let ground = ground_after(drawn.is_ok(), (instance.glass.is_drawn_on(), instance.glass.waits()), lent);
        if drawn.is_ok() {
            instance.reach = notch.reach(DpiScale::from_dots_per_inch(instance.dpi), &frame(instance.glass.is_drawn_on()));
            let cut = in_pixels(&instance.reach, instance.dpi);
            if instance.cut != cut {
                instance.handle.set_hit_region(&cut);
                instance.cut = cut;
            }
            if !instance.shown {
                // Made on top of every window: under its bar before it shows.
                instance.handle.place_below(instance.bar.bits());
                instance.window.show();
                instance.shown = true;
            }
        }
        if let Err(error) = &fitted {
            self.note_render_failure("notch resize failed", error);
        }
        if let Err(error) = &drawn {
            self.note_render_failure("notch draw failed", error);
        }
        self.lend_ground(ground);
        self.arm_notch_timer();
        self.follow_notch_on_glass();
        self.cover_after_loss(stood);
    }

    /// Have the notch's bar draw on the ground `lent` by the notch, or on its
    /// own, and draw it so when that is new.
    pub(super) fn lend_ground(&mut self, lent: Option<LentGround>) {
        let Some(bar) = self.shelf.notch.as_ref().map(|notch| notch.bar) else {
            return;
        };
        for index in 0..self.bars.len() {
            let ground = lent.filter(|_| self.bars[index].handle == bar);
            if self.bars[index].lend_ground(ground) {
                self.draw_bar_now(index);
            }
        }
    }

    /// The bar at `index` drew: on a lens, what is written on it says where
    /// its ground thins.
    pub(in crate::app::state) fn follow_bar_ground(&self, index: usize) {
        let bar = &self.bars[index];
        let Some(instance) = self.shelf.notch.as_ref().filter(|notch| notch.bar == bar.handle) else {
            return;
        };
        let look = self.settings.bar_glass.as_deref().filter(|_| self.notch_may_have_glass());
        if look.is_some_and(|look| bar.bar.glass_tint(look) != instance.tint) {
            instance.handle.invalidate_all();
        }
    }

    pub(super) fn arm_notch_timer(&self) {
        let Some(instance) = &self.shelf.notch else {
            return;
        };
        let composed = instance.surface.has_glass() && self.notch_may_have_glass();
        match instance.notch.wait(Instant::now(), composed) {
            Some(wait) => drop(instance.handle.start_interval_timer(NOTCH_TIMER, wait)),
            None => instance.handle.stop_timer(NOTCH_TIMER),
        }
    }

    /// Returns whether `timer` was one of the notch's.
    pub(in crate::app::state) fn on_notch_timer(&mut self, window: WindowHandle, timer: TimerId) -> bool {
        if timer != NOTCH_TIMER {
            return self.on_answer_timer(window, timer);
        }
        window.stop_timer(NOTCH_TIMER);
        self.draw_notch_now();
        true
    }
}
