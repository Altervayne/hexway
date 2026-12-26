//! A bar's window changed size or DPI: its surface follows the window, and
//! after a DPI change the reserved appbar space is asserted again at the new
//! scale, except while the displays settle.

// -- Crate Imports --
use super::AppState;
use crate::error::Error;
use crate::platform::{PhysicalSize, WindowHandle};

// ##############
// # Bar resize #
// ##############

impl AppState {
    /// The bar window `window` was resized to `physical_size` at `dpi`; a
    /// window that is no bar's is left alone.
    pub(super) fn on_bar_resize(&mut self, window: WindowHandle, physical_size: PhysicalSize, dpi: u32) {
        let settling = self.topology_settling;
        let Some(index) = self.bars.iter().position(|bar| bar.handle == window) else {
            return;
        };
        let bar_instance = &mut self.bars[index];

        // While the displays settle, the stored bounds may name a monitor that is
        // gone, so only the surface follows the window; the reconcile re-asserts
        // every bar once the displays are still.
        let resized = if bar_instance.dpi != dpi && !settling {
            // DPI changed: rescale the thickness from the logical constant and
            // re-assert the reserved appbar space at the new scale.
            let monitor_bounds = bar_instance.monitor_bounds;
            bar_instance.reassert_at(monitor_bounds, dpi)
        } else {
            bar_instance
                .surface
                .resize(physical_size, dpi)
                .map_err(Error::from)
        };

        if let Err(error) = resized {
            self.note_render_failure("surface resize failed", &error);
        }
        self.draw_bar_now(index);
        self.follow_notch();
        // A hidden popped-out bar draws nothing, so its rows and its line
        // follow the new size here.
        if self.bars[index].pop.is_some() {
            self.apply_pop_region(index);
            self.show_edge_line(index);
        }
    }
}
