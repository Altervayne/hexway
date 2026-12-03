//! Hover previews of a bar's windows; a pinned app with no window says its
//! name on the hover card instead. A preview comes up 400 ms after the pointer rests
//! on a button; once one is up, moving to another swaps it at once; it goes
//! 300 ms after the pointer has left both the buttons and the preview, judged
//! when that time is up, since the bar's leave and the preview's enter can
//! arrive in either order (`hover_act` decides). A preview never takes the
//! focus and never comes up over Start, a held surface or a drag. A click on
//! its button holds it as the picker, in place (`preview_hold`); it rises and
//! fades as `preview_surface` shows. A rest on a card peeks its window
//! (`window_peek`), and anything that settles the preview ends the peek.

// -- Std Imports --
use std::time::Duration;

// -- Crate Imports --
use super::AppState;
use super::timers::surface_timers::PEEK_TIMER;
use super::timers::{FLYOUT_MOTION_TIMER, PREVIEW_HIDE_TIMER, PREVIEW_SHOW_TIMER};
use super::window_peek::DesktopPeeker;
use crate::app::windows::peek_rules::PeekHover;
use crate::app::windows::preview_rules::{Hover, PreviewMotion, Surface, hover_act};
use crate::platform::WindowHandle;
use crate::ui::{WindowButtonHit, WindowFlyout};

/// How long a preview stays once the pointer has left it. How long a hover
/// rests before one comes up is a setting.
const HIDE_AFTER: Duration = Duration::from_millis(300);

/// What the hover keeps of a preview.
#[derive(Default)]
pub(super) struct PreviewState {
    /// The button a preview waits out its hover for.
    pub(super) pending: Option<(WindowHandle, u64)>,
    /// The pointer is over the preview.
    pub(super) pointer_inside: bool,
    /// The hide is counting.
    pub(super) hide_armed: bool,
    /// Where its motion stands.
    pub(super) motion: PreviewMotion,
    /// Windows whose thumbnail DWM refused while this surface is up: their
    /// cards show icons.
    pub(super) refused: Vec<u64>,
    /// The bar and group button a file drag's rest opened this surface for,
    /// and whether the drag has left both, so it closes when the wait ends.
    pub(super) drag_rest: Option<(WindowHandle, u64)>,
    pub(super) drag_left: bool,
    /// The surface takes drags too while a drag's rest opened it.
    pub(super) drop_target: Option<crate::platform::DropTargetRegistration>,
    /// The pointer's rest on its cards, the window one peeks, and where the
    /// pointer last moved on it, in its DIPs.
    pub(super) peek: PeekHover<DesktopPeeker>,
    pub(super) peek_point: Option<crate::render::LogicalPoint>,
}

impl AppState {
    /// The preview up now, for which bar and slot; a held surface is none.
    pub(super) fn preview_showing(&self) -> Option<(WindowHandle, u64)> {
        let flyout = self.flyout.flyout.as_ref()?;
        let shown = self.flyout.visible && !self.flyout.preview.motion.is_closing();
        match (shown && !flyout.is_held(), self.flyout.opened_for) {
            (true, Some((bar, WindowButtonHit::Slot(key)))) => Some((bar, key)),
            _ => None,
        }
    }

    /// What is up, as the hover over `bar` sees it.
    fn surface_for(&self, bar: WindowHandle) -> Surface {
        let held = self
            .flyout
            .flyout
            .as_ref()
            .is_some_and(WindowFlyout::is_held);
        match self.preview_showing() {
            _ if self.flyout.visible && held => Surface::Held,
            Some((shown_on, key)) if shown_on == bar => Surface::Preview(key),
            Some(_) => Surface::Elsewhere,
            None if self.flyout.visible => Surface::Elsewhere,
            None => Surface::Nothing,
        }
    }

    /// The pointer over `bar` rests on `hovered`, or on no window button.
    pub(super) fn on_bar_hover(&mut self, bar: WindowHandle, hovered: Option<WindowButtonHit>) {
        // A button newly hovered has its app's jump list read ahead of its menu.
        let slot = match hovered {
            Some(WindowButtonHit::Slot(key)) => Some(key),
            _ => None,
        };
        self.prefetch_jump_list(bar, slot);
        if self.merge_tip_shown() {
            return;
        }
        let instance = self.bars.iter().find(|instance| instance.handle == bar);
        let dragging = instance.is_some_and(|instance| instance.bar.is_dragging());
        let over = match hovered {
            Some(WindowButtonHit::Slot(key)) if self.hive_of_key(key).is_some() => Some(key),
            Some(WindowButtonHit::Slot(_)) if !self.settings.effective.window_list.previews => None,
            Some(WindowButtonHit::Slot(key)) => self
                .slot_on(bar, key)
                .filter(|slot| !slot.windows.is_empty())
                .map(|slot| slot.key),
            _ => None,
        };
        let state = &self.flyout.preview;
        let act = hover_act(Hover {
            surface: self.surface_for(bar),
            blocked: self.start.visible || self.status_flyout.visible || dragging,
            pending: state
                .pending
                .filter(|(on, _)| *on == bar)
                .map(|(_, key)| key),
            over,
            hide_armed: state.hide_armed,
        });
        let host = self.host.handle();
        if act.stop_wait {
            self.cancel_preview_wait();
        }
        if act.stop_hide {
            host.stop_timer(PREVIEW_HIDE_TIMER);
            self.flyout.preview.hide_armed = false;
        }
        if act.start_hide {
            let started = host.start_interval_timer(PREVIEW_HIDE_TIMER, HIDE_AFTER);
            self.flyout.preview.note_hide_start(started);
        }
        if let Some(key) = act.wait {
            self.flyout.preview.pending = Some((bar, key));
            let delay = Duration::from_millis(self.settings.effective.window_list.preview_delay);
            let _ = host.start_interval_timer(PREVIEW_SHOW_TIMER, delay);
        }
        if let Some(key) = act.swap {
            self.open_preview(bar, key, false);
        }
    }

    /// The hover rested long enough: the preview comes up, if the pointer is
    /// still on that button and nothing else is open.
    pub(super) fn on_preview_show_timer(&mut self) {
        self.host.handle().stop_timer(PREVIEW_SHOW_TIMER);
        let Some((bar, key)) = self.flyout.preview.pending.take() else {
            return;
        };
        let instance = self.bars.iter().find(|instance| instance.handle == bar);
        let still = instance.is_some_and(|instance| {
            instance.bar.hovered_window_button() == Some(WindowButtonHit::Slot(key))
                && !instance.bar.is_dragging()
        });
        let busy = self.start.visible
            || self.status_flyout.visible
            || matches!(self.surface_for(bar), Surface::Held);
        if still && !busy {
            self.open_preview(bar, key, true);
        }
    }

    /// The pointer has been away long enough: the preview goes, unless the
    /// pointer is back over it or over a window button of its bar.
    pub(super) fn on_preview_hide_timer(&mut self) {
        self.host.handle().stop_timer(PREVIEW_HIDE_TIMER);
        self.flyout.preview.hide_armed = false;
        let Some((bar, _)) = self.preview_showing() else {
            return;
        };
        let over_button = self
            .bars
            .iter()
            .find(|instance| instance.handle == bar)
            .and_then(|instance| instance.bar.hovered_window_button())
            .is_some();
        if self.flyout.preview.leaves(over_button) {
            self.close_preview();
        }
    }

    /// The pointer entered or left the preview.
    pub(super) fn note_preview_pointer(&mut self, inside: bool) {
        self.flyout.preview.pointer_inside = inside;
        if self.preview_showing().is_none() {
            return;
        }
        let host = self.host.handle();
        if inside {
            host.stop_timer(PREVIEW_HIDE_TIMER);
            self.flyout.preview.hide_armed = false;
        } else if !self.flyout.preview.hide_armed {
            let started = host.start_interval_timer(PREVIEW_HIDE_TIMER, HIDE_AFTER);
            self.flyout.preview.note_hide_start(started);
        }
    }

    /// A press: no preview comes up from the hover it ended.
    pub(super) fn cancel_preview_wait(&mut self) {
        self.flyout.preview.pending = None;
        self.host.handle().stop_timer(PREVIEW_SHOW_TIMER);
    }

    /// Stop a preview's waits and timers, and forget the drag's rest that
    /// opened a picker: what opens next, or the surface closing by any path,
    /// starts fresh.
    pub(super) fn end_preview_motion(&mut self) {
        let host = self.host.handle();
        for timer in [PREVIEW_SHOW_TIMER, PREVIEW_HIDE_TIMER, FLYOUT_MOTION_TIMER, PEEK_TIMER] {
            host.stop_timer(timer);
        }
        self.flyout.preview.settle();
    }
}

impl PreviewState {
    /// The hide timer's start: counting only when it started; a failure is
    /// reported and leaves the hide free to arm again.
    pub(super) fn note_hide_start<E: std::fmt::Display>(&mut self, started: Result<(), E>) {
        self.hide_armed = started.is_ok();
        if let Err(error) = started {
            eprintln!("hexway: the preview's hide could not be timed: {error}");
        }
    }

    /// The hide's time is up: the preview goes unless the pointer is over a
    /// window button of its bar or over the preview.
    pub(super) fn leaves(&self, over_button: bool) -> bool {
        !over_button && !self.pointer_inside
    }

    /// Nothing waits, nothing moves, nothing peeks, the pointer is nowhere on
    /// the surface (a closed surface sends no leave), and no drag's rest holds
    /// the surface.
    pub(super) fn settle(&mut self) {
        self.peek.end();
        self.pending = None;
        self.pointer_inside = false;
        self.hide_armed = false;
        self.motion.hold();
        self.drag_rest = None;
        self.drag_left = false;
    }
}
