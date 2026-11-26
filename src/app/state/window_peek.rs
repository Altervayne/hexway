//! Peeking a preview card's window, as Windows' taskbar does: the pointer
//! resting on a card shows its window in place over the faded desktop, with
//! the preview kept above it (`peek_rules` decides when). Only cards peek, on
//! a surface that is up with no submenu beside it; the gaps between cards
//! keep a peek up. Leaving the surface, any other pointer event on it, a key
//! while it has the focus, the foreground changing (Alt+Tab; an unfocused
//! preview hears no key, so typing into another window ends nothing until
//! the foreground moves), the preview fading or closing by any path, a
//! render recovery, a quit, or the card's window going ends it; the peek
//! also ends when its hold drops, and from the panic hook.

// -- Crate Imports --
use super::AppState;
use super::timers::surface_timers::PEEK_TIMER;
use crate::app::status::TimerAsk;
use crate::app::windows::peek_rules::{PeekOver, PeekStep, Peeker};
use crate::platform::{ForeignWindow, LivePeek, WindowHandle};
use crate::render::LogicalPoint;
use crate::ui::WindowFlyout;

/// The desktop's peek: DWM's, through the platform's hold on it.
#[derive(Default)]
pub(super) struct DesktopPeeker {
    live: Option<LivePeek>,
}

impl Peeker for DesktopPeeker {
    fn peek(&mut self, window: ForeignWindow, above: WindowHandle) -> bool {
        // A switch keeps the desktop faded between the two; a refused one
        // drops the hold, which ends the peek up.
        let peeked = match self.live.take() {
            Some(live) => live.switch(window, above).map(|()| live),
            None => LivePeek::start(window, above),
        };
        self.live = peeked.ok();
        self.live.is_some()
    }

    fn end(&mut self) {
        self.live = None;
    }
}

impl AppState {
    /// The pointer moved on the surface to `point`, in its DIPs, or did
    /// anything else (`None`).
    pub(super) fn follow_peek(&mut self, point: Option<LogicalPoint>) {
        self.flyout.preview.peek_point = point;
        let over = match (point, self.peek_surface()) {
            (Some(point), Some(surface)) => surface.card_window_at(point).map_or(PeekOver::Gap, PeekOver::Card),
            _ => PeekOver::Away,
        };
        let step = self.flyout.preview.peek.hover(over);
        self.apply_peek_step(step);
    }

    /// The surface whose cards may peek: up, with no submenu beside it.
    fn peek_surface(&self) -> Option<&WindowFlyout> {
        let instance = &self.flyout;
        instance.flyout.as_ref().filter(|_| instance.visible && !instance.submenu.visible)
    }

    fn apply_peek_step(&mut self, step: PeekStep) {
        let host = self.host.handle();
        match step.timer {
            TimerAsk::Keep => {}
            TimerAsk::Stop => host.stop_timer(PEEK_TIMER),
            TimerAsk::Start(wait) => {
                let _ = host.start_interval_timer(PEEK_TIMER, wait);
            }
        }
        if let Some(card) = step.peek {
            self.peek_card(card);
        }
    }

    /// The pointer rested on a card long enough: its window peeks.
    pub(super) fn on_peek_timer(&mut self) {
        self.host.handle().stop_timer(PEEK_TIMER);
        if let Some(card) = self.flyout.preview.peek.rested() {
            self.peek_card(card);
        }
    }

    /// Peek the window of `card` while the surface is up and the card still
    /// shows that window; else end any peek.
    fn peek_card(&mut self, card: u64) {
        let window = self.flyout.visible.then(|| self.shown_window(card)).flatten();
        let above = self.flyout.handle;
        self.flyout.preview.peek.show(card, window, above);
    }

    /// End the wait and any peek, bringing every window back.
    pub(super) fn end_peek(&mut self) {
        self.host.handle().stop_timer(PEEK_TIMER);
        self.flyout.preview.peek.end();
    }

    /// After a draw: the cards may have moved under a still pointer. The
    /// peek follows the card now under it, and ends when none is, when its
    /// window went, or when the surface is down.
    pub(super) fn keep_peek_on_shown(&mut self) {
        let Some(card) = self.flyout.preview.peek.peeking() else {
            return;
        };
        let point = self.flyout.preview.peek_point;
        let under = point.and_then(|point| self.peek_surface()?.card_window_at(point));
        match under {
            Some(now) if now != card => self.peek_card(now),
            Some(_) if self.shown_window(card).is_some() => {}
            _ => self.end_peek(),
        }
    }
}
