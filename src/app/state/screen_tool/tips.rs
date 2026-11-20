//! Tips on a screen tool's bar. The pointer's rest on a button or a toggle
//! that carries one shows it after the hover card's rest, under the control
//! and clear of the hint plate hung under the bar, since the bar sits too
//! near the top of the screen for a tip over it; a press, a leave, a close
//! under way or the session's end hides it
//! at once, and a tip shown swaps to the next control's without waiting. The
//! tip is a `TipSurface`, made at the first tip and left out of captures only
//! while a recording runs.
//! Hexsnap's chip has one for its History button, shown as the pointer
//! reaches it.

// -- Std Imports --
use std::time::{Duration, Instant};

// -- Crate Imports --
use super::super::AppState;
use super::super::timers::OVERLAY_TIP_TIMER;
use super::ScreenTool;
use super::active_tool::ActiveTool;
use crate::app::status::{CardStep, CardTiming, TimerAsk};
use crate::app::tip_surface::{TipLook, TipPlace, TipStand, TipSurface};
use crate::platform::{ScreenRectangle, enumerate_monitors};
use crate::render::{DpiScale, LogicalRect, RenderDevice};
use crate::ui::copy::{HISTORY, KeyPart, combo_parts, layout_legend};
use crate::ui::{BarControl, CardContent, pick_shortcut, snap_shortcut, span_shortcut};

/// A control of one overlay's bar, by the overlay's place.
type TipOwner = (usize, BarControl);

/// The tip's timing, its window once made, and its clock.
#[derive(Default)]
pub(super) struct TipSide {
    timing: CardTiming<TipOwner>,
    surface: Option<TipSurface>,
    started: Option<Instant>,
}

impl ScreenTool {
    /// Whether a recording is counting down or running: a tip is then left
    /// out of captures.
    pub(in crate::app::state) fn recording_runs(&self) -> bool {
        self.recording.is_some()
    }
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

    /// The tip showing is worded again, as the bar it stands under now says
    /// it: a key held or let go changes what some tips say.
    pub(super) fn reword_overlay_tip(&mut self) {
        if let Some(owner) = self.screen_tool.tip.timing.shown() {
            self.show_overlay_tip(owner);
        }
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
        let combo = match &session.tool {
            ActiveTool::Span(_) => span_shortcut(control),
            ActiveTool::Pick(_) => pick_shortcut(control, session.kept.is_some()),
            ActiveTool::Snap(tool) => snap_shortcut(control, tool),
        };
        combo.map(|combo| combo_parts(&combo, self.catalog(), &layout_legend)).unwrap_or_default()
    }

    fn show_overlay_tip(&mut self, (index, control): TipOwner) {
        let (palette, style, motion) = (self.settings.palette, self.settings.effective.look.start_style, self.motion_scale);
        let recording = self.screen_tool.recording_runs();
        let overlay = self.screen_tool.session.as_ref().and_then(|session| session.overlays.get(index));
        let shown = overlay.filter(|overlay| overlay.bar.tipped_hover() == Some(control)).and_then(|overlay| {
            overlay.bar.hovered_tip().map(|(words, rect, floor)| (words, (rect, floor), overlay.bounds, overlay.dpi))
        });
        let Some((words, (rect, floor), bounds, dpi)) = shown else {
            return self.screen_tool.tip.surface.iter_mut().for_each(TipSurface::hide);
        };
        let chord = self.tip_chord(control);
        let anchor = tip_anchor(bounds, DpiScale::from_dots_per_inch(dpi), rect, floor);
        if self.screen_tool.tip.surface.is_none() {
            match TipSurface::new(&self.render_device) {
                Ok(surface) => self.screen_tool.tip.surface = Some(surface),
                Err(error) => return eprintln!("hexway: the tip is unavailable: {error}"),
            }
        }
        let Some(surface) = self.screen_tool.tip.surface.as_mut() else {
            return;
        };
        let place = TipPlace { anchor, screen: bounds, dpi, side: TipStand::Under };
        let content = CardContent { title: None, lines: words.lines().map(str::to_owned).collect() };
        let look = TipLook { style, palette: &palette, motion, recording };
        let drawn = surface.show(&self.render_device, (&content, &chord), (place, look));
        if let Err(error) = drawn {
            self.note_render_failure("a tip failed", &error);
        }
    }
}

impl AppState {
    /// The pointer moved on or off Hexsnap's chip: the tip of its History
    /// button shows at once while the pointer is on it, and goes as it
    /// leaves.
    pub(super) fn follow_chip_tip(&mut self) {
        let window = self.screen_tool.snap_chip.window.as_ref();
        let Some((rect, handle)) = window.and_then(|window| Some((window.chip.history_hovered()?, window.handle))) else {
            return self.hide_chip_tip();
        };
        let (bounds, dpi) = (handle.screen_bounds(), handle.dpi());
        let scale = DpiScale::from_dots_per_inch(dpi);
        let on = |value: f32, from: i32| from + scale.logical_to_physical(value);
        let anchor = ScreenRectangle {
            left: on(rect.left, bounds.left),
            top: on(rect.top, bounds.top),
            right: on(rect.right, bounds.left),
            bottom: on(rect.bottom, bounds.top),
        };
        let monitors = enumerate_monitors().unwrap_or_default();
        let holds = |screen: &ScreenRectangle| anchor.left >= screen.left && anchor.left < screen.right && anchor.top >= screen.top && anchor.top < screen.bottom;
        let screen = monitors.iter().map(|monitor| monitor.bounds).find(holds).unwrap_or(bounds);
        // The chip's own style, as it draws.
        let (palette, style, motion) = (self.settings.palette, self.settings.effective.look.bar_style, self.motion_scale);
        let recording = self.screen_tool.recording_runs();
        if self.screen_tool.snap_chip.tip.is_none() {
            match TipSurface::new(&self.render_device) {
                Ok(surface) => self.screen_tool.snap_chip.tip = Some(surface),
                Err(error) => return eprintln!("hexway: the tip is unavailable: {error}"),
            }
        }
        let content = CardContent { title: None, lines: vec![self.catalog().text(HISTORY).to_owned()] };
        let Some(surface) = self.screen_tool.snap_chip.tip.as_mut() else {
            return;
        };
        let look = TipLook { style, palette: &palette, motion, recording };
        let place = TipPlace { anchor, screen, dpi, side: TipStand::Under };
        if let Err(error) = surface.show(&self.render_device, (&content, &[]), (place, look)) {
            self.note_render_failure("a tip failed", &error);
        }
    }

    /// The chip's tip goes at once.
    pub(super) fn hide_chip_tip(&mut self) {
        self.screen_tool.snap_chip.tip.iter_mut().for_each(TipSurface::hide);
    }
}

/// The rectangle a bar control's tip stands under, on the desktop: the
/// control's own span across and from its top down to `floor`, the edge it
/// must clear (the hint plate's bottom, or the bar's), both in the overlay's
/// DIPs on a screen at `bounds`.
fn tip_anchor(bounds: ScreenRectangle, scale: DpiScale, control: LogicalRect, floor: f32) -> ScreenRectangle {
    let physical = |value: f32| scale.logical_to_physical(value);
    ScreenRectangle {
        left: bounds.left + physical(control.left),
        top: bounds.top + physical(control.top),
        right: bounds.left + physical(control.right),
        bottom: bounds.top + physical(floor.max(control.bottom)),
    }
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::tip_anchor;
    use crate::app::tip_surface::{TipPlace, TipStand, tip_origin};
    use crate::platform::ScreenRectangle;
    use crate::render::{DpiScale, LogicalRect};

    const SCREEN: ScreenRectangle = ScreenRectangle { left: 1920, top: 0, right: 3840, bottom: 1080 };
    /// A bar control 16 to 48 DIP down, 400 to 432 across.
    const CONTROL: LogicalRect = LogicalRect { left: 400.0, top: 16.0, right: 432.0, bottom: 48.0 };

    /// A 100 by 44 panel with an 8 pixel margin, 8 off the anchor.
    fn top_of(anchor: ScreenRectangle) -> i32 {
        tip_origin(TipPlace { anchor, screen: SCREEN, dpi: 96, side: TipStand::Under }, (116, 60), (8, 8)).1 + 8
    }

    #[test]
    fn a_bar_tip_stands_under_the_hint_plate_when_it_shows_and_under_the_bar_when_not() {
        let scale = DpiScale::from_dots_per_inch(96);
        let under_plate = tip_anchor(SCREEN, scale, CONTROL, 90.0);
        assert_eq!(under_plate, ScreenRectangle { left: 2320, top: 16, right: 2352, bottom: 90 });
        assert_eq!(top_of(under_plate), 98, "8 under the plate's bottom edge");
        let under_bar = tip_anchor(SCREEN, scale, CONTROL, 54.0);
        assert_eq!(top_of(under_bar), 62, "8 under the bar's bottom edge");
        assert_eq!(tip_anchor(SCREEN, scale, CONTROL, 0.0).bottom, 48, "never above the control's own bottom");
    }

    #[test]
    fn a_bar_tip_follows_the_screen_s_scale_and_keeps_inside_the_screen() {
        let scale = DpiScale::from_dots_per_inch(144);
        let anchor = tip_anchor(SCREEN, scale, CONTROL, 90.0);
        assert_eq!((anchor.left, anchor.bottom), (1920 + 600, 135), "DIPs to the screen's pixels");
        let at_the_edge = LogicalRect { left: 1270.0, right: 1280.0, ..CONTROL };
        let edge = tip_anchor(SCREEN, scale, at_the_edge, 90.0);
        let place = TipPlace { anchor: edge, screen: SCREEN, dpi: 144, side: TipStand::Under };
        let (left, _) = tip_origin(place, (116, 60), (8, 8));
        assert_eq!(left + 116, 3840, "clamped to the screen's right edge");
    }
}
