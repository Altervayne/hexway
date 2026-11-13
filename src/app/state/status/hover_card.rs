//! The hover card on the UI thread: one never-activated, click-through
//! window shared by every element that carries a card (the clock, the
//! status cluster, the Notifications element, Hexway's indicators, the
//! tray's icons, the toolbar buttons under a preview). The pointer's moves
//! over a bar, over the tray's open face and over a preview feed the card's
//! timing; a press, Start, a menu, a drag or any other
//! status panel sends it away. It stands 8 DIP off the bar, or off a face's
//! cell over the face's other cells, centred on its element, held inside the
//! work area, on the element's screen at that screen's DPI. A card whose
//! words change while it shows may grow, never shrink. Once its fade has
//! run, its window hides. Its surface moves to a rebuilt render device with
//! every other surface.

// -- Std Imports --
use std::time::Instant;

// -- Crate Imports --
use super::super::AppState;
use super::super::timers::surface_timers::{CARD_FADED_TIMER, HOVER_CARD_TIMER};
use super::card_owners::CardOwner;
use super::placement::card_placement;
use crate::app::status::{CardStep, CardTiming, TimerAsk};
use crate::error::Error;
use crate::platform::{PhysicalSize, ScreenRectangle, Window, WindowHandle, create_card_window};
use crate::render::{
    Color, DpiScale, LogicalPoint, LogicalRect, MotionScale, Presence, RenderDevice, SurfaceOpacity, Timing,
    WindowSurface,
};
use super::history_card::history_action_content;
use crate::ui::motion::HOVER;
use crate::ui::{CARD_MARGIN, CardContent, CardTarget, HoverCardLayout, HoverCardPainter, clock_card};

/// How the card arrives and fades.
const ARRIVE: Timing = HOVER.enter;
const FADE: Timing = HOVER.exit;
/// How far off the bar the panel stands.
const OFF_BAR: f32 = 8.0;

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
    pub(super) showing: Option<(CardOwner, LogicalRect, f32)>,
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
        let step = if pressed || self.card_blockers().block(false) {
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

    /// The pointer moved over, left or pressed on the tray's open face or the
    /// History panel: a hidden icon's card, or an action icon's tip, follows,
    /// over the panel's other parts.
    pub(in crate::app::state) fn follow_face_card_hover(&mut self, pressed: bool) {
        let step = if pressed || self.card_blockers().block(true) {
            self.status.card.timing.cancel()
        } else {
            let face = self.status_flyout.handle;
            let tray = self.tray_face_hovered().map(|(id, _)| CardTarget::TrayIcon(id));
            let action = || self.history_action_hovered().map(|(act, _)| CardTarget::HistoryAction(act));
            let over = tray.or_else(action).map(|target| (face, target));
            let now = self.status.card.now();
            self.status.card.timing.hover(over, now)
        };
        self.apply_card_step(step);
    }

    /// The pointer moved over, left or pressed on the window list's preview:
    /// a toolbar button's words follow, over the card's other parts.
    pub(in crate::app::state) fn follow_toolbar_card(&mut self, pressed: bool) {
        let preview = self.flyout.handle;
        let hovered = self.flyout.flyout.as_ref().and_then(|flyout| flyout.hovered_toolbar_button());
        let over = hovered.map(|(_, window, id)| (preview, CardTarget::ThumbButton { window, id }));
        let step = if pressed || over.is_some_and(|owner| self.card_busy(Some(owner))) {
            self.status.card.timing.cancel()
        } else {
            let now = self.status.card.now();
            self.status.card.timing.hover(over, now)
        };
        self.apply_card_step(step);
    }

    /// The card's timer fired.
    pub(in crate::app::state) fn on_hover_card_timer(&mut self) {
        let now = self.status.card.now();
        let busy = self.card_busy(self.status.card.timing.current());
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
            match self.card_anchor(owner) {
                Some(rect) => {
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
        if self.on_face((bar, target)) {
            if let CardTarget::HistoryAction(act) = target {
                return Some(history_action_content(act, self.catalog()));
            }
            return self.tray_card_content(target);
        }
        if let (true, CardTarget::ThumbButton { window, id }) = (self.on_preview((bar, target)), target) {
            let tip = self.flyout.flyout.as_ref()?.toolbar_tip(window, id)?;
            return Some(CardContent { title: None, lines: vec![tip] });
        }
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
        self.place_card(owner, anchor, &layout);
    }

    fn place_card(&mut self, owner: CardOwner, anchor: LogicalRect, layout: &HoverCardLayout) {
        let Some((edge, dpi, bounds, work_area, on_face)) = self.card_ground(owner) else {
            return;
        };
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
        // A face's card stands off its cell, over the face's other cells.
        let inner = if on_face { anchor_screen } else { bounds };
        let placed = card_placement((edge, inner, anchor_screen), size, (physical(OFF_BAR), physical(CARD_MARGIN)), work_area);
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
        } else {
            let _ = self.host.handle().start_interval_timer(CARD_FADED_TIMER, FADE.duration);
        }
    }

    /// The card's fade has run: its window hides, unless a card came back.
    pub(in crate::app::state) fn on_hover_card_faded(&mut self) {
        self.host.handle().stop_timer(CARD_FADED_TIMER);
        if let Some(card) = self.status.card.window.as_mut().filter(|card| !card.shown) {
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
