//! The hub's input folding: keys edit the query, move the selection, activate
//! or dismiss; the pointer hovers, presses and clicks rows and scrolls the
//! list. Each fold reports whether anything visible changed.

// -- Crate Imports --
use super::{
    Hub, HubKey, HubKeyEvent, HubKeyOutcome, HubPointerEvent, HubPointerOutcome, ROW_HEIGHT,
};
use crate::render::LogicalPoint;
use crate::ui::widget::WidgetAction;

/// How many rows one wheel notch scrolls.
const WHEEL_ROWS_PER_NOTCH: f32 = 3.0;

impl Hub {
    /// Fold one key event into the hub, reporting whether it changed anything and
    /// any action or dismissal it produced.
    pub fn on_key(&mut self, event: HubKeyEvent) -> HubKeyOutcome {
        match event {
            HubKeyEvent::Character(character) => {
                self.query.push(character);
                self.refilter_after_query_change();
                HubKeyOutcome {
                    needs_redraw: true,
                    action: WidgetAction::None,
                    dismiss: false,
                }
            }
            HubKeyEvent::Pressed(HubKey::Backspace) => {
                // A backspace on an already-empty query changes nothing, so it must
                // not repaint: the same diff-against-previous discipline the bar
                // keeps for idle pointer moves.
                if self.query.pop().is_none() {
                    return Self::unchanged();
                }
                self.refilter_after_query_change();
                HubKeyOutcome {
                    needs_redraw: true,
                    action: WidgetAction::None,
                    dismiss: false,
                }
            }
            HubKeyEvent::Pressed(HubKey::ArrowDown) => self.move_selection(1),
            HubKeyEvent::Pressed(HubKey::ArrowUp) => self.move_selection(-1),
            HubKeyEvent::Pressed(HubKey::Enter) => HubKeyOutcome {
                needs_redraw: false,
                action: self.selected_activation(),
                dismiss: false,
            },
            HubKeyEvent::Pressed(HubKey::Escape) => HubKeyOutcome {
                needs_redraw: false,
                action: WidgetAction::None,
                dismiss: true,
            },
        }
    }

    /// Fold one pointer event into the hub, reporting whether it changed anything
    /// and any action a completed click produced.
    pub fn on_pointer(&mut self, event: HubPointerEvent) -> HubPointerOutcome {
        let previous_selected = self.selected;
        let previous_scroll = self.scroll_offset;
        let previous_pressed = self.pressed_row;
        let mut action = WidgetAction::None;

        match event {
            HubPointerEvent::Moved { position } => {
                // Hovering a row selects it, so the pointer and keyboard share one
                // selection. A move off every row leaves the selection where it is.
                if let Some(filtered_index) = self.row_at(position) {
                    self.selected = filtered_index;
                }
            }
            HubPointerEvent::Exited => {
                // The pointer left the list; keep the selection so a returning
                // pointer or a key press resumes from the same row.
            }
            HubPointerEvent::Pressed { position } => {
                let hit = self.row_at(position);
                self.pressed_row = hit;
                if let Some(filtered_index) = hit {
                    self.selected = filtered_index;
                }
            }
            HubPointerEvent::Released { position } => {
                // A click is a press and a release on the same row.
                if let Some(filtered_index) = self.row_at(position) {
                    if self.pressed_row == Some(filtered_index) {
                        action = self.activation_at(filtered_index);
                    }
                }
                self.pressed_row = None;
            }
            HubPointerEvent::Wheel { delta } => {
                self.apply_wheel(delta);
            }
        }

        let needs_redraw = self.selected != previous_selected
            || self.scroll_offset != previous_scroll
            || self.pressed_row != previous_pressed;
        HubPointerOutcome {
            needs_redraw,
            action,
        }
    }

    // ===================
    //  Internal helpers.
    // ===================

    /// A no-op key outcome: nothing changed, so nothing repaints.
    fn unchanged() -> HubKeyOutcome {
        HubKeyOutcome {
            needs_redraw: false,
            action: WidgetAction::None,
            dismiss: false,
        }
    }

    /// Recompute the filtered indices after the query changed, then reset the
    /// selection to the top of the new results and scroll back to it. A query edit
    /// is a fresh search, so starting from the first match is the natural place.
    fn refilter_after_query_change(&mut self) {
        let needle = self.query.to_lowercase();
        self.filtered = self
            .items
            .iter()
            .enumerate()
            .filter(|(_, item)| needle.is_empty() || item.label.to_lowercase().contains(&needle))
            .map(|(index, _)| index)
            .collect();
        self.selected = 0;
        self.scroll_offset = 0.0;
    }

    /// Move the selection by `step` rows within the filtered list, clamped to its
    /// ends, and scroll to keep the new selection visible. Reports a redraw only
    /// when the selection actually moved; a move at an end is a no-op.
    fn move_selection(&mut self, step: isize) -> HubKeyOutcome {
        if self.filtered.is_empty() {
            return Self::unchanged();
        }
        let last_index = self.filtered.len() - 1;
        let target = (self.selected as isize + step).clamp(0, last_index as isize) as usize;
        if target == self.selected {
            return Self::unchanged();
        }
        self.selected = target;
        self.scroll_selection_into_view();
        HubKeyOutcome {
            needs_redraw: true,
            action: WidgetAction::None,
            dismiss: false,
        }
    }

    /// Adjust `scroll_offset` so the selected row is fully within the viewport,
    /// using the height cached from the last draw. Scrolls up when the selection is
    /// above the view and down when it is below, then clamps to the scroll range.
    fn scroll_selection_into_view(&mut self) {
        let selection_top = self.selected as f32 * ROW_HEIGHT;
        let selection_bottom = selection_top + ROW_HEIGHT;
        if selection_top < self.scroll_offset {
            self.scroll_offset = selection_top;
        } else if selection_bottom > self.scroll_offset + self.viewport_height {
            self.scroll_offset = selection_bottom - self.viewport_height;
        }
        self.scroll_offset = self
            .scroll_offset
            .clamp(0.0, self.maximum_scroll(self.viewport_height));
    }

    /// Scroll the list by a wheel notch, clamped to the scroll range. A positive
    /// delta is away from the user, which scrolls the list up (toward the top).
    fn apply_wheel(&mut self, delta: i32) {
        let notches = delta as f32 / 120.0;
        self.scroll_offset -= notches * WHEEL_ROWS_PER_NOTCH * ROW_HEIGHT;
        self.scroll_offset = self
            .scroll_offset
            .clamp(0.0, self.maximum_scroll(self.viewport_height));
    }

    /// The furthest the list can scroll: the total row height beyond the viewport,
    /// or zero when every row already fits.
    pub(super) fn maximum_scroll(&self, viewport_height: f32) -> f32 {
        (self.filtered.len() as f32 * ROW_HEIGHT - viewport_height).max(0.0)
    }

    /// The filtered-row index under `position`, resolved against the last drawn
    /// placement. The half-open `contains` keeps a point on a shared edge from
    /// matching two rows.
    fn row_at(&self, position: LogicalPoint) -> Option<usize> {
        self.row_placement
            .iter()
            .find(|(_, bounds)| bounds.contains(position))
            .map(|(filtered_index, _)| *filtered_index)
    }

    /// The activation of the currently selected filtered row, or `None` when the
    /// filtered list is empty (an empty search matches nothing to activate).
    fn selected_activation(&self) -> WidgetAction {
        self.activation_at(self.selected)
    }

    /// The activation of the filtered row at `filtered_index`, cloned so it outlives
    /// the borrow, or `None` when the index is out of range.
    fn activation_at(&self, filtered_index: usize) -> WidgetAction {
        self.filtered
            .get(filtered_index)
            .map(|&item_index| self.items[item_index].activation.clone())
            .unwrap_or(WidgetAction::None)
    }
}
