//! A window button dragged to a new place on its bar. The new order holds in
//! memory for the session, for that bar alone (bars that list every screen's
//! windows share one, `shared_order`); when a pinned button moved,
//! the pins' order is saved too, as one undoable edit of the bar's own
//! history. Among pins the saved order always wins (`in_dragged_order`), so
//! undoing a pin reorder is never hidden by the order kept in memory.

// -- Crate Imports --
use super::AppState;
use crate::app::windows::grouping::pins_in_order;
use crate::app::windows::shared_order::{OrderBar, order_of, store_order};
use crate::config::{StoreOperation, WindowScope};
use crate::locale::TextKey;
use crate::platform::WindowHandle;

/// What the bar's history calls a reorder of its pins.
const REORDER_PINS: TextKey = TextKey::new("bar.history.reorder_pins");

impl AppState {
    /// The order the slots of `bar` were dragged into, if any: the shared one
    /// for a bar that lists every screen's windows.
    pub(super) fn dragged_order(&self, bar: WindowHandle) -> &[u64] {
        order_of(bar, &self.order_bars(), &self.windows.order)
    }

    /// Keep `order` as `bar`'s, on every bar that shares it.
    pub(super) fn keep_order(&mut self, bar: WindowHandle, order: Vec<u64>) {
        let bars = self.order_bars();
        store_order(bar, order, &bars, &mut self.windows.order);
    }

    fn order_bars(&self) -> Vec<OrderBar<WindowHandle>> {
        self.bars
            .iter()
            .map(|bar| OrderBar {
                handle: bar.handle,
                shared: bar.spec.window_scope == WindowScope::AllScreens,
                main: bar.spec.is_main,
            })
            .collect()
    }

    /// The slot `key` on `bar` was dropped at `index` of the order.
    pub(super) fn reorder_slot(&mut self, bar: WindowHandle, key: u64, index: usize) {
        let Some((_, slots)) = self
            .windows
            .slots_by_bar
            .iter()
            .find(|(handle, _)| *handle == bar)
        else {
            return;
        };
        let mut order: Vec<u64> = slots.iter().map(|slot| slot.key).collect();
        let Some(from) = order.iter().position(|slot| *slot == key) else {
            return;
        };
        let moved_pin = slots[from].pin.is_some();
        order.remove(from);
        order.insert(index.min(order.len()), key);
        let pins = pins_in_order(&order, slots);
        self.keep_order(bar, order);
        let records = self.settings.session.store().pins().to_vec();
        let reordered = pins.iter().enumerate().any(|(at, pin)| at != *pin);
        if moved_pin && reordered {
            let operations: Vec<StoreOperation> = pins
                .iter()
                .enumerate()
                .filter_map(|(at, pin)| {
                    records.get(*pin).map(|record| StoreOperation::SetKey {
                        section: record.record_name(),
                        key: "order".to_owned(),
                        value: (at + 1).to_string(),
                    })
                })
                .collect();
            self.commit_bar_edit(REORDER_PINS, &operations);
        }
        self.refresh_window_lists();
    }
}
