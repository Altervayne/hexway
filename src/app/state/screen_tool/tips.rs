//! Tips on a screen tool's bar. The pointer's rest on a button or a toggle
//! that carries one shows it after the hover card's rest, beside the
//! control; a press, a leave, a close under way or the session's end hides it
//! at once, and a tip shown swaps to the next control's without waiting. The
//! tip is a `TipSurface`, left out of captures, made at the first tip.

// -- Std Imports --
use std::time::{Duration, Instant};

// -- Crate Imports --
use super::super::AppState;
use super::super::timers::OVERLAY_TIP_TIMER;
use crate::app::status::{CardStep, CardTiming, TimerAsk};
use super::active_tool::ToolKind;
use crate::app::tip_surface::{TipLook, TipPlace, TipSide as Side, TipSurface};
use crate::platform::ScreenRectangle;
use crate::render::{DpiScale, RenderDevice};
use crate::ui::copy::{KeyPart, combo_parts, layout_legend};
use crate::ui::{BarControl, CardContent, pick_shortcut, span_shortcut};

/// A control of one overlay's bar, by the overlay's place.
type TipOwner = (usize, BarControl);

/// The tip's timing, its window once made, and its clock.
#[derive(Default)]
pub(super) struct TipSide {
    timing: CardTiming<TipOwner>,
    surface: Option<TipSurface>,
    started: Option<Instant>,
}

impl TipSide {
    fn now(&mut self) -> Duration {
        self.started.get_or_insert_with(Instant::now).elapsed()
    }

    /// Move the window onto `device`, when it was made.
    pub(super) fn rebind(&mut self, device: &RenderDevice) -> Result<(), crate::render::Error> {
        self.surface.as_mut().map_or(Ok(()), |surface| surface.rebind(device))
    }
}

impl AppState {
    /// The pointer moved over, left or pressed on the bar of the overlay at
    /// `index`: the tip follows.
    pub(super) fn follow_overlay_tip(&mut self, index: usize, pressed: bool) {
        let session = self.screen_tool.session.as_ref().filter(|session| session.cues.closing().is_none());
        let over = session.and_then(|session| session.overlays.get(index)).and_then(|overlay| overlay.bar.tipped_hover());
        let tip = &mut self.screen_tool.tip;
        let step = match pressed {
            true => tip.timing.cancel(),
            false => {
                let now = tip.now();
                tip.timing.hover(over.map(|control| (index, control)), now)
            }
        };
        self.apply_tip_step(step);
    }

    /// The rest before a tip, or its stay after the pointer left, has run.
    pub(in crate::app::state) fn on_overlay_tip_timer(&mut self) {
        let busy = self.screen_tool.session.as_ref().is_none_or(|session| session.cues.closing().is_some());
        let tip = &mut self.screen_tool.tip;
        let now = tip.now();
        let step = tip.timing.timer(now, busy);
        self.apply_tip_step(step);
    }

    /// Any tip goes at once, and its timer stops.
    pub(super) fn drop_overlay_tip(&mut self) {
        let step = self.screen_tool.tip.timing.cancel();
        self.apply_tip_step(step);
        self.host.handle().stop_timer(OVERLAY_TIP_TIMER);
    }

    fn apply_tip_step(&mut self, step: CardStep<TipOwner>) {
        let host = self.host.handle();
        match step.timer {
            TimerAsk::Keep => {}
            TimerAsk::Stop => host.stop_timer(OVERLAY_TIP_TIMER),
            TimerAsk::Start(wait) => {
                let _ = host.start_interval_timer(OVERLAY_TIP_TIMER, wait);
            }
        }
        if let Some(owner) = step.show {
            self.show_overlay_tip(owner);
        }
        if step.hide {
            self.screen_tool.tip.surface.iter_mut().for_each(TipSurface::hide);
        }
    }

    /// The chord chips of the key `control` answers to, from the tables;
    /// none for a control with no key.
    fn tip_chord(&self, control: BarControl) -> Vec<KeyPart> {
        let Some(session) = self.screen_tool.session.as_ref() else {
            return Vec::new();
        };
        let combo = match session.tool.kind() {
            ToolKind::Span => span_shortcut(control),
            ToolKind::Pick => pick_shortcut(control, session.kept.is_some()),
        };
        combo.map(|combo| combo_parts(&combo, self.catalog(), &layout_legend)).unwrap_or_default()
    }

    fn show_overlay_tip(&mut self, (index, control): TipOwner) {
        let (palette, style, motion) = (self.settings.palette, self.settings.effective.look.start_style, self.motion_scale);
        let overlay = self.screen_tool.session.as_ref().and_then(|session| session.overlays.get(index));
        let shown = overlay.filter(|overlay| overlay.bar.tipped_hover() == Some(control)).and_then(|overlay| {
            overlay.bar.hovered_tip().map(|(words, rect)| (words, rect, overlay.bounds, overlay.dpi))
        });
        let Some((words, rect, bounds, dpi)) = shown else {
            return self.screen_tool.tip.surface.iter_mut().for_each(TipSurface::hide);
        };
        let chord = self.tip_chord(control);
        let scale = DpiScale::from_dots_per_inch(dpi);
        let physical = |value: f32| scale.logical_to_physical(value);
        let anchor = ScreenRectangle {
            left: bounds.left + physical(rect.left),
            top: bounds.top + physical(rect.top),
            right: bounds.left + physical(rect.right),
            bottom: bounds.top + physical(rect.bottom),
        };
        if self.screen_tool.tip.surface.is_none() {
            match TipSurface::new(&self.render_device) {
                Ok(surface) => self.screen_tool.tip.surface = Some(surface),
                Err(error) => return eprintln!("hexway: the tip is unavailable: {error}"),
            }
        }
        let Some(surface) = self.screen_tool.tip.surface.as_mut() else {
            return;
        };
        // The hint plate hangs under the bar, so a tip prefers the other side.
        let place = TipPlace { anchor, screen: bounds, dpi, side: Side::Above };
        let content = CardContent { title: None, lines: vec![words] };
        let look = TipLook { style, palette: &palette, motion };
        let drawn = surface.show(&self.render_device, (&content, &chord), (place, look));
        if let Err(error) = drawn {
            self.note_render_failure("a tip failed", &error);
        }
    }
}
