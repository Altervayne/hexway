//! A popped-out islands bar whose islands show one by one, or that keeps its
//! status island out: each island is a layer of its own, the bar window stays
//! at rest, and a reveal brings out the island under the pointer (with each
//! on its own) or every island, sliding in, while hiding fades every island
//! out but the kept one. The pointer reaches a shown island, and the
//! outermost rows under a hidden one; a rest or a press there is that
//! island's.

// -- Std Imports --
use std::time::Duration;

// -- Crate Imports --
use super::super::AppState;
use super::super::start_lifecycle::StartSource;
use super::island_rules::{hidden_islands, out_after_reveal};
use super::rules::{CORNER_REST, in_caption_corner, rest_holds};
use super::{LEAVE, REST_TIMER, SLID_TIMER};
use crate::config::IslandsReveal;
use crate::platform::{MouseButton, MouseEvent, WindowHandle, mouse_button_held};
use crate::render::{MotionScale, Presence};

impl AppState {
    /// Whether the bar at `index` shows its islands one by one or keeps its
    /// status island out.
    pub(in crate::app::state) fn pop_layered(&self, index: usize) -> bool {
        let instance = &self.bars[index];
        instance.spec.form == crate::config::BarForm::Islands
            && instance.pop.as_ref().is_some_and(|pop| {
                pop.settings.islands_reveal == IslandsReveal::Each
                    || pop.settings.keep_status_visible
            })
    }

    /// The islands of the bar at `index` that hide now: every island while a
    /// bar that hides as a whole hides.
    pub(super) fn hiding_islands(&self, index: usize) -> Vec<usize> {
        let instance = &self.bars[index];
        let Some(pop) = instance.pop.as_ref() else {
            return Vec::new();
        };
        let kept = if pop.layered && pop.settings.keep_status_visible {
            instance.bar.status_islands()
        } else {
            Vec::new()
        };
        let out = if pop.layered {
            pop.out.as_deref()
        } else {
            None
        };
        hidden_islands(instance.bar.island_count(), pop.shown, out, &kept)
    }

    /// Bring the islands of the bar at `index` in line with how it pops out:
    /// layers of their own when they show one by one or one stays out, drawn
    /// in the bar otherwise. The bar window rests while its islands are
    /// layers, and hides as a whole again when they are not.
    pub(in crate::app::state) fn follow_island_layers(&mut self, index: usize) {
        let layered = self.pop_layered(index);
        let instance = &mut self.bars[index];
        let Some(pop) = instance.pop.as_mut() else {
            if instance.bar.set_hidden_islands(None) {
                instance.handle.invalidate_all();
            }
            return;
        };
        if pop.layered != layered {
            pop.layered = layered;
            pop.out = None;
            let presence = if layered || pop.shown {
                Presence::Rest(1.0)
            } else {
                let edge = instance.spec.edge;
                let thickness = instance.spec.band_thickness_logical;
                Presence::LeaveTo {
                    offset: super::rules::slide_offset(edge, thickness),
                    timing: LEAVE,
                }
            };
            let set = instance
                .surface
                .set_presence(presence, MotionScale::Off)
                .and_then(|()| instance.surface.commit());
            if let Err(error) = set {
                self.note_render_failure("bar presence failed", &error);
            }
        }
        let hidden = layered.then(|| self.hiding_islands(index));
        let instance = &mut self.bars[index];
        if instance.bar.set_hidden_islands(hidden) {
            instance.handle.invalidate_all();
        }
    }

    /// Bring out the island `at` of the bar at `index` (with each on its own)
    /// or every island.
    pub(super) fn show_islands(&mut self, index: usize, at: Option<usize>) {
        let partners = at.map(|island| self.bars[index].bar.island_partners(island)).unwrap_or_default();
        let Some(pop) = self.bars[index].pop.as_mut() else {
            return;
        };
        if pop.aside {
            return;
        }
        let each = pop.settings.islands_reveal == IslandsReveal::Each;
        let out = out_after_reveal(each, pop.shown, pop.out.as_deref(), at).map(|mut out| {
            for partner in partners {
                if !out.contains(&partner) {
                    out.push(partner);
                }
            }
            out
        });
        if pop.shown && out == pop.out {
            return;
        }
        pop.out = out;
        pop.shown = true;
        pop.rest_from = None;
        let handle = self.bars[index].handle;
        handle.stop_timer(SLID_TIMER);
        handle.stop_timer(REST_TIMER);
        self.follow_island_layers(index);
        self.apply_pop_region(index);
        self.draw_bar_now(index);
        self.show_edge_line(index);
    }

    /// Hide every island of the bar at `index` but a kept one: they fade out,
    /// and the edge takes the pointer again once they are gone.
    pub(super) fn hide_islands(&mut self, index: usize) {
        let Some(pop) = self.bars[index].pop.as_mut() else {
            return;
        };
        pop.shown = false;
        pop.out = None;
        pop.hide_armed = false;
        self.follow_island_layers(index);
        self.draw_bar_now(index);
        let slide = self.motion_scale.apply(LEAVE).duration;
        let handle = self.bars[index].handle;
        if slide.is_zero() || handle.start_interval_timer(SLID_TIMER, slide).is_err() {
            self.on_slid(index);
        }
    }

    /// A pointer event on a popped-out bar whose islands are layers. A rest
    /// or a press on a hidden island's rows is that island's, and goes no
    /// further; anything else is as on a bar that shows. Returns whether the
    /// event was taken here.
    pub(super) fn on_layered_pop_mouse(
        &mut self,
        index: usize,
        window: WindowHandle,
        event: MouseEvent,
    ) -> bool {
        let instance = &self.bars[index];
        let position = match event {
            MouseEvent::Moved { position } | MouseEvent::Pressed { position, .. } => Some(position),
            _ => None,
        };
        let local = position.map(|position| instance.surface.to_bar_local(position));
        let along = local.map(|local| {
            if instance.spec.edge.is_horizontal() {
                local.x
            } else {
                local.y
            }
        });
        let hiding = self.hiding_islands(index);
        let island = along
            .and_then(|along| instance.bar.island_at(along))
            .filter(|island| hiding.contains(island));
        match (event, island, local, along) {
            (MouseEvent::Moved { .. }, Some(_), Some(local), _) => {
                if mouse_button_held() {
                    self.end_island_rest(index);
                    return true;
                }
                let edge = instance.spec.edge;
                let length = instance.bar.length();
                let pop = self.bars[index].pop.as_mut().expect("a popped-out bar");
                if pop.rest_from.is_some_and(|from| rest_holds(from, local)) {
                    return true;
                }
                pop.rest_from = Some(local);
                let rest = if in_caption_corner(edge, local, length) {
                    CORNER_REST
                } else {
                    Duration::from_millis(u64::from(pop.settings.reveal_delay_on(edge)))
                };
                if window.start_interval_timer(REST_TIMER, rest).is_err() {
                    self.show_islands(index, island);
                }
                true
            }
            (
                MouseEvent::Pressed {
                    button: MouseButton::Left,
                    ..
                },
                Some(island),
                _,
                Some(along),
            ) => {
                let on_start = instance.bar.start_island() == Some(island)
                    && instance
                        .bar
                        .start_span()
                        .is_some_and(|(start, end)| along >= start && along < end);
                self.show_islands(index, Some(island));
                let anchor = self.bars[index].bar.start_button_anchor();
                if let (true, Some(anchor)) = (on_start, anchor) {
                    self.open_start(StartSource::Bar { window, anchor });
                }
                true
            }
            (MouseEvent::Pressed { .. }, Some(_), _, _) => true,
            _ => {
                if matches!(event, MouseEvent::Exited | MouseEvent::CaptureLost) {
                    self.end_island_rest(index);
                }
                self.on_shown_pop_mouse(index, window, event);
                false
            }
        }
    }

    /// The pointer stopped resting on a hidden island's rows.
    fn end_island_rest(&mut self, index: usize) {
        self.bars[index].handle.stop_timer(REST_TIMER);
        if let Some(pop) = self.bars[index].pop.as_mut() {
            pop.rest_from = None;
        }
    }
}
