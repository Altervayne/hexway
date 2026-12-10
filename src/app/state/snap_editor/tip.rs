//! Tips in a Hexsnap editor. The pointer's rest on a rail cell or on Done
//! shows the control's tip after the hover card's rest: a rail cell's beside
//! the cell, Done's under it. A press, a leave, the window losing the front
//! or changing size, or its close hides it, and a tip shown swaps to the next
//! control's without waiting. The tip is a `TipSurface`, made at the first
//! tip and shared by every editor, left out of captures only while a
//! recording runs.

// -- Std Imports --
use std::time::{Duration, Instant};

// -- Crate Imports --
use super::super::AppState;
use super::super::settings_windows::tip_anchor;
use super::super::timers::EDITOR_TIP_TIMER;
use crate::app::status::{CardStep, CardTiming, TimerAsk};
use crate::app::tip_surface::{TipLook, TipPlace, TipStand, TipSurface};
use crate::platform::WindowHandle;
use crate::render::RenderDevice;
use crate::ui::{CardContent, EditorTipOwner};

/// A control of one editor window.
type TipOwner = (WindowHandle, EditorTipOwner);

/// The tip's timing, its window once made, and its clock.
#[derive(Default)]
pub(super) struct EditorTipSide {
    timing: CardTiming<TipOwner>,
    surface: Option<TipSurface>,
    started: Option<Instant>,
}

impl EditorTipSide {
    fn now(&mut self) -> Duration {
        self.started.get_or_insert_with(Instant::now).elapsed()
    }

    /// Move the window onto `device`, when it was made.
    pub(super) fn rebind(&mut self, device: &RenderDevice) -> Result<(), crate::render::Error> {
        self.surface.as_mut().map_or(Ok(()), |surface| surface.rebind(device))
    }
}

/// Which side of its control a tip stands on: a rail cell's beside it, Done's
/// under it.
fn side_of(owner: EditorTipOwner) -> TipStand {
    match owner {
        EditorTipOwner::Tool(_) => TipStand::Beside,
        EditorTipOwner::Done | EditorTipOwner::Transport(_) | EditorTipOwner::Bar | EditorTipOwner::RangeEnd(_) => TipStand::Under,
    }
}

impl AppState {
    /// The pointer moved, left or pressed in the editor `window`: the tip
    /// follows. A press hides it at once.
    pub(super) fn follow_editor_tip(&mut self, window: WindowHandle) {
        let editor = self.snap_editors.find(window);
        let over = editor.and_then(|editor| editor.view.tip_owner()).map(|owner| (window, owner));
        let pressed = editor.is_some_and(|editor| editor.view.holds_press());
        let tip = &mut self.snap_editors.tip;
        let step = match pressed {
            true => tip.timing.cancel(),
            false => {
                let now = tip.now();
                tip.timing.hover(over, now)
            }
        };
        self.apply_editor_tip_step(step);
    }

    /// The rest before a tip, or its stay after the pointer left, has run.
    pub(in crate::app::state) fn on_editor_tip_timer(&mut self) {
        let busy = self.snap_editors.open.is_empty();
        let tip = &mut self.snap_editors.tip;
        let now = tip.now();
        let step = tip.timing.timer(now, busy);
        self.apply_editor_tip_step(step);
    }

    /// Any tip goes at once, and its timer stops.
    pub(super) fn drop_editor_tip(&mut self) {
        let step = self.snap_editors.tip.timing.cancel();
        self.apply_editor_tip_step(step);
        self.host.handle().stop_timer(EDITOR_TIP_TIMER);
    }

    fn apply_editor_tip_step(&mut self, step: CardStep<TipOwner>) {
        let host = self.host.handle();
        match step.timer {
            TimerAsk::Keep => {}
            TimerAsk::Stop => host.stop_timer(EDITOR_TIP_TIMER),
            TimerAsk::Start(wait) => {
                let _ = host.start_interval_timer(EDITOR_TIP_TIMER, wait);
            }
        }
        if let Some(owner) = step.show {
            self.show_editor_tip(owner);
        }
        if step.hide {
            self.snap_editors.tip.surface.iter_mut().for_each(TipSurface::hide);
        }
    }

    fn show_editor_tip(&mut self, (window, owner): TipOwner) {
        let (palette, style, motion) = (self.settings.palette, self.settings.effective.look.start_style, self.motion_scale);
        let recording = self.screen_tool.recording_runs();
        let shown = self.snap_editors.find(window).and_then(|editor| {
            let tip = editor.view.tip(owner, self.catalog())?;
            let handle = editor.handle;
            let screen = handle.monitor_work_area().unwrap_or_else(|| handle.screen_bounds());
            let (origin, dpi) = (handle.client_origin(), handle.dpi());
            let anchor = tip_anchor((origin.x, origin.y), dpi, tip.anchor);
            Some((tip, TipPlace { anchor, screen, dpi, side: side_of(owner) }))
        });
        let Some((tip, place)) = shown else {
            return self.snap_editors.tip.surface.iter_mut().for_each(TipSurface::hide);
        };
        if self.snap_editors.tip.surface.is_none() {
            match TipSurface::new(&self.render_device) {
                Ok(surface) => self.snap_editors.tip.surface = Some(surface),
                Err(error) => return eprintln!("hexway: the tip is unavailable: {error}"),
            }
        }
        let Some(surface) = self.snap_editors.tip.surface.as_mut() else {
            return;
        };
        let content = CardContent { title: None, lines: tip.words };
        let look = TipLook { style, palette: &palette, motion, recording };
        if let Err(error) = surface.show(&self.render_device, (&content, &tip.chord), (place, look)) {
            self.note_render_failure("a tip failed", &error);
        }
    }
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::side_of;
    use crate::app::tip_surface::TipStand;
    use crate::config::EditorTool;
    use crate::ui::{EditorTipOwner, TransportPart};

    #[test]
    fn a_rail_cell_s_tip_stands_beside_it_and_done_s_under_it() {
        assert_eq!(side_of(EditorTipOwner::Tool(EditorTool::Pen)), TipStand::Beside);
        assert_eq!(side_of(EditorTipOwner::Done), TipStand::Under);
        assert_eq!(side_of(EditorTipOwner::Transport(TransportPart::Mute)), TipStand::Under, "the dock's, which has no room beside");
    }
}
