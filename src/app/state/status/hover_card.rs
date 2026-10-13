//! The hover card on the UI thread: one never-activated, click-through
//! window shared by every element that carries a card (the clock, the
//! status cluster, the Notifications element, Hexway's indicators). The
//! pointer's moves over a bar feed the card's timing; a press, Start, a menu,
//! a status panel or a drag sends it away. It stands 8 DIP off the bar,
//! centred on its element, held inside the work area, on the element's
//! screen at that screen's DPI. A card whose words change while it shows
//! may grow, never shrink. Its surface moves to a rebuilt render device
//! with every other surface.

// -- Std Imports --
use std::time::Instant;

// -- Crate Imports --
use super::super::AppState;
use super::super::timers::HOVER_CARD_TIMER;
use super::placement::card_placement;
use crate::app::status::{CardStep, CardTiming, TimerAsk};
use crate::error::Error;
use crate::platform::{PhysicalSize, ScreenRectangle, Window, WindowHandle, create_card_window};
use crate::render::{
    Color, DpiScale, Easing, LogicalPoint, LogicalRect, MotionScale, Presence, RenderDevice, SurfaceOpacity, Timing,
    WindowSurface,
};
use crate::ui::{CARD_MARGIN, CardContent, CardTarget, HoverCardLayout, HoverCardPainter, clock_card};

/// How the card arrives and fades.
const ARRIVE: Timing = Timing::new(83, Easing::Linear);
const FADE: Timing = Timing::new(120, Easing::Accelerate);
/// How far off the bar the panel stands.
const OFF_BAR: f32 = 8.0;

/// What a card belongs to: its bar and its element.
type CardOwner = (WindowHandle, CardTarget);

/// The card's window. Field order is drop order: the surface releases
/// before the window is destroyed.
pub(in crate::app::state) struct HoverCardWindow {
    handle: WindowHandle,
    surface: WindowSurface,
    shown: bool,
    window: Window,
}

/// The card's timing, its window once made, and what it shows.
#[derive(Default)]
pub(in crate::app::state) struct CardSide {
    timing: CardTiming<CardOwner>,
    window: Option<HoverCardWindow>,
    /// What shows, its element's rect in its bar's DIPs, and its width.
    showing: Option<(CardOwner, LogicalRect, f32)>,
    /// Where the card's clock starts.
    started: Option<Instant>,
}

impl CardSide {
    fn now(&mut self) -> std::time::Duration {
        self.started.get_or_insert_with(Instant::now).elapsed()
    }

    /// Move the window onto `device`, when it was made.
    pub(in crate::app::state) fn rebind(&mut self, device: &RenderDevice) -> Result<(), crate::render::Error> {
        match self.window.as_mut() {
            Some(card) => card.surface.rebind(device),
            None => Ok(()),
        }
    }
}

impl AppState {
    /// The pointer moved over, left or pressed on `bar`: the card follows.
    pub(in crate::app::state) fn follow_card_hover(&mut self, bar: WindowHandle, pressed: bool) {
        let instance = self.bars.iter().find(|instance| instance.handle == bar);
        let step = if pressed || self.card_held_off() {
            self.status.card.timing.cancel()
        } else {
            let over = instance.and_then(|instance| instance.bar.hovered_card()).map(|(target, _)| (bar, target));
            let now = self.status.card.now();
            self.status.card.timing.hover(over, now)
        };
        self.apply_card_step(step);
    }

    /// The bars changed, or Start, a menu, a panel or Settings opens: a card
    /// goes at once.
    pub(in crate::app::state) fn drop_hover_card(&mut self) {
        let step = self.status.card.timing.cancel();
        self.apply_card_step(step);
    }

    /// Whether something held is up that no card may show over: Start, a
    /// menu or the window list's surface, a status panel, a drag, or a lost
    /// render device.
    fn card_held_off(&self) -> bool {
        self.start.visible
            || self.flyout.visible
            || self.status_flyout.visible
            || self.render_device_lost
            || self.bars.iter().any(|instance| instance.bar.is_dragging())
    }

    /// The card's timer fired.
    pub(in crate::app::state) fn on_hover_card_timer(&mut self) {
        let now = self.status.card.now();
        let busy = self.card_held_off();
        let step = self.status.card.timing.timer(now, busy);
        self.apply_card_step(step);
    }

    fn apply_card_step(&mut self, step: CardStep<CardOwner>) {
        let host = self.host.handle();
        match step.timer {
            TimerAsk::Keep => {}
            TimerAsk::Stop => host.stop_timer(HOVER_CARD_TIMER),
            TimerAsk::Start(wait) => {
                let _ = host.start_interval_timer(HOVER_CARD_TIMER, wait);
            }
        }
        if let Some(owner) = step.show.filter(|owner| !self.tray_popup_instead(owner.1)) {
            let rect = self.bar_for(owner.0).and_then(|instance| instance.bar.hovered_card());
            match rect.filter(|(target, _)| *target == owner.1) {
                Some((_, rect)) => {
                    self.status.card.showing = Some((owner, rect, 0.0));
                    self.draw_hover_card();
                }
                None => self.hide_hover_card(),
            }
        }
        if step.hide {
            self.hide_hover_card();
        }
    }

    /// What `owner`'s card says now; `None` when it says nothing.
    fn card_content(&self, (bar, target): CardOwner) -> Option<CardContent> {
        if target != CardTarget::Clock {
            let instance = self.bars.iter().find(|instance| instance.handle == bar);
            return instance.and_then(|instance| instance.bar.card_content(target));
        }
        let (now, _) = super::super::calendar::local_moment()?;
        let look = &self.settings.effective.look;
        let weeks = look.start_style == crate::config::BarStyle::Console;
        let week = weeks.then(|| self.calendar.region().weeks.week_of(now.today).week);
        Some(clock_card(now.today, week, &self.world_clock_lines(), self.catalog()))
    }

    /// The card's words changed while it shows: draw them, never narrower.
    pub(in crate::app::state) fn refresh_hover_card(&mut self) {
        if self.status.card.timing.shown().is_some() && self.status.card.showing.is_some() {
            self.draw_hover_card();
        }
    }

    fn draw_hover_card(&mut self) {
        let Some((owner, anchor, width)) = self.status.card.showing else {
            return;
        };
        let Some(content) = self.card_content(owner) else {
            return self.hide_hover_card();
        };
        if self.status.card.window.is_none() {
            match make_card_window(&self.render_device) {
                Ok(card) => self.status.card.window = Some(card),
                Err(error) => {
                    eprintln!("hexway: the hover card is unavailable: {error}");
                    return;
                }
            }
        }
        let measure = self.render_device.text_core().measure_context();
        let layout = content.layout(&|text, style| measure.measure_text(text, style).width, width);
        self.status.card.showing = Some((owner, anchor, layout.size.width));
        self.place_card(owner.0, anchor, &layout);
    }

    fn place_card(&mut self, bar_window: WindowHandle, anchor: LogicalRect, layout: &HoverCardLayout) {
        let Some(bar) = self.bars.iter().find(|bar| bar.handle == bar_window) else {
            return;
        };
        let (edge, dpi, bounds) = (bar.spec.edge, bar.dpi, bar.handle.screen_bounds());
        let work_area = bar.handle.monitor_work_area().unwrap_or(bar.monitor_bounds);
        let scale = DpiScale::from_dots_per_inch(dpi);
        let physical = |value: f32| scale.logical_to_physical(value);
        let window_size = layout.window_size();
        let size = (physical(window_size.width), physical(window_size.height));
        let anchor_screen = ScreenRectangle {
            left: bounds.left + physical(anchor.left),
            top: bounds.top + physical(anchor.top),
            right: bounds.left + physical(anchor.right),
            bottom: bounds.top + physical(anchor.bottom),
        };
        let placed = card_placement((edge, bounds, anchor_screen), size, (physical(OFF_BAR), physical(CARD_MARGIN)), work_area);
        let style = self.settings.effective.look.start_style;
        let palette = self.settings.palette;
        let motion = self.motion_scale;
        let Some(card) = self.status.card.window.as_mut() else {
            return;
        };
        card.handle.move_to(placed);
        let presence = if card.shown {
            Presence::Rest(1.0)
        } else {
            Presence::ShowFrom { offset: LogicalPoint { x: 0.0, y: 0.0 }, timing: ARRIVE }
        };
        let pixels = PhysicalSize { width: size.0.max(1) as u32, height: size.1.max(1) as u32 };
        let mut painter = HoverCardPainter::new(layout, style, &palette);
        let drawn = card
            .surface
            .resize(pixels, dpi)
            .and_then(|()| card.surface.set_presence(presence, motion))
            .and_then(|()| card.surface.draw_with_layers(&self.render_device, Color::TRANSPARENT, motion, &mut painter));
        match drawn {
            Ok(()) => {
                if !card.shown {
                    card.window.show();
                }
                card.shown = true;
            }
            Err(error) => self.note_render_failure("hover card draw failed", &error),
        }
    }

    /// The card goes: it fades, then its window hides.
    pub(in crate::app::state) fn hide_hover_card(&mut self) {
        self.status.card.showing = None;
        self.close_tray_popup();
        let motion = self.motion_scale;
        let Some(card) = self.status.card.window.as_mut().filter(|card| card.shown) else {
            return;
        };
        card.shown = false;
        let faded = card.surface.set_presence(Presence::FadeOut(FADE), motion).and_then(|()| card.surface.commit());
        if faded.is_err() || motion == MotionScale::Off {
            card.window.hide();
        }
    }
}

/// The card's window and surface, hidden until its first card.
fn make_card_window(device: &RenderDevice) -> Result<HoverCardWindow, Error> {
    let placement = ScreenRectangle { left: 0, top: 0, right: 64, bottom: 44 };
    let window = create_card_window(placement)?;
    let mut surface =
        device.create_window_surface(window.handle(), PhysicalSize { width: 64, height: 44 }, 96, SurfaceOpacity::Translucent)?;
    surface.set_presence(Presence::Hidden, MotionScale::Off)?;
    Ok(HoverCardWindow { handle: window.handle(), surface, shown: false, window })
}
