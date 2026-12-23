//! Putting a moved bar where it was let go: another edge of its own screen
//! as an edge edit, or another screen as a move that swaps the two screens'
//! bars, each one settings step, weighed like any other change.

// -- Crate Imports --
use super::super::AppState;
use super::move_bar::can_land;
use super::move_steps::MoveTarget;
use super::settings_screens::bar_target;
use crate::config::{BarEdit, BarKey, DockEdge, IdContext, MoveBars, move_bar_operations};
use crate::platform::WindowHandle;
use crate::ui::copy::Phrase;
use crate::ui::settings_copy as copy;
use crate::ui::{edge_name, screen_number};

impl AppState {
    /// Put `bar` at `target`: another edge of its own screen, or another
    /// screen. A screen that took a dock during the drag keeps its bars.
    pub(super) fn put_bar_at(&mut self, bar: WindowHandle, target: MoveTarget) {
        let Some(from) = self.screen_of_bar(bar) else {
            return;
        };
        if !can_land(&self.settings.effective.screen_bars, from, target.screen) {
            return;
        }
        if target.screen != from {
            self.commit_bar_move(from, target.screen, target.edge);
            return;
        }
        let Some(device) = self
            .settings
            .screens
            .get(from)
            .map(|screen| screen.monitor.device_name.clone())
        else {
            return;
        };
        let mut label = Phrase::new(copy::STEP_SCREEN_CHOICE)
            .with_copy("choice", edge_name(target.edge))
            .with("number", screen_number(&device, from + 1).to_string());
        if let Some(step) = copy::SCREEN_EDGE.step {
            label = label.with_copy("setting", step);
        }
        self.commit_screen_edit(&device, BarEdit::Edge(target.edge), label, None);
    }

    /// The `config.ini` line, if any, setting what a move between the
    /// screens at `from` and `to` would write on either: what a bar shows, or
    /// whether it shows.
    fn move_lock(&self, from: usize, to: usize) -> Option<String> {
        let effective = &self.settings.effective;
        [from, to]
            .into_iter()
            .filter_map(|index| self.settings.screens.get(index))
            .find_map(|screen| {
                [BarKey::Profile, BarKey::Enabled]
                    .into_iter()
                    .find_map(|key| {
                        effective
                            .screen_lock(key, &screen.monitor.device_name)
                            .map(|lock| lock.text())
                    })
            })
    }

    /// Move the bar of the screen at `from` to the screen at `to`, on `edge`,
    /// as one step; the bar `to` had takes `from`.
    pub(in crate::app::state) fn commit_bar_move(
        &mut self,
        from: usize,
        to: usize,
        edge: DockEdge,
    ) {
        if let Some(lock) = self.move_lock(from, to) {
            eprintln!("hexway: the bar was not moved: config.ini sets {lock}");
            let line = Phrase::new(copy::SET_IN_CONFIG_BY_LINE).with("line", lock);
            self.announce_in_settings(line, None);
            return;
        }
        let held_ids = self.held_ids();
        let screens = &self.settings.screens;
        let bars = &self.settings.effective.screen_bars;
        let (Some(from_screen), Some(from_bar), Some(to_screen), Some(to_bar)) = (
            screens.get(from),
            bars.get(from),
            screens.get(to),
            bars.get(to),
        ) else {
            return;
        };
        let operations = move_bar_operations(
            self.settings.session.store(),
            &bar_target(from_screen, from_bar),
            &bar_target(to_screen, to_bar),
            edge,
            MoveBars {
                moving_profile: from_bar.profile,
                displaced_edge: to_bar.edge,
                displaced_profile: to_bar.profile,
                displaced_enabled: to_bar.enabled,
            },
            IdContext {
                source: &mut self.record_ids,
                held_ids: &held_ids,
            },
        );
        if operations.is_empty() {
            return;
        }
        let device = to_screen.monitor.device_name.clone();
        let label = Phrase::new(copy::STEP_MOVE_BAR)
            .with("number", screen_number(&device, to + 1).to_string())
            .with_copy("edge", copy::EDGES_IN_SENTENCE[edge_place(edge)]);
        self.commit_checked(label, operations, None, None, Some(&device));
    }
}

/// An edge's place among the edges said inside a sentence.
fn edge_place(edge: DockEdge) -> usize {
    match edge {
        DockEdge::Top => 0,
        DockEdge::Bottom => 1,
        DockEdge::Left => 2,
        DockEdge::Right => 3,
    }
}
