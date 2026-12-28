//! Where the notch stands: on the main screen's top bar while the setting is
//! on, right under the bar's window in the order, through a fullscreen app and
//! back, at the bar's place, size and scale.

// -- Std Imports --
use std::time::Instant;

// -- Crate Imports --
use super::super::AppState;
use super::NotchInstance;
use crate::config::BarStyle;
use crate::platform::{PhysicalSize, ScreenRectangle};
use crate::render::{DpiScale, Error, LogicalSize};
use crate::ui::ShelfNotch;

/// The notch's window over the bar's window `band` at `dpi`: from the same corner, as
/// wide, and `high`.
pub(super) fn notch_placement(band: ScreenRectangle, dpi: u32, high: f32) -> ScreenRectangle {
    let height = DpiScale::from_dots_per_inch(dpi).logical_to_physical(high);
    ScreenRectangle { bottom: band.top + height, ..band }
}

/// Whether the maximized `window` is on `screen`, by its middle.
pub(super) fn fills(window: ScreenRectangle, screen: ScreenRectangle) -> bool {
    let (across, down) = ((window.left + window.right) / 2, (window.top + window.bottom) / 2);
    (screen.left..screen.right).contains(&across) && (screen.top..screen.bottom).contains(&down)
}

impl NotchInstance {
    /// Move the window to `placed` at `dpi`, the picture in it as large.
    fn stand_at(&mut self, placed: ScreenRectangle, dpi: u32) -> Result<(), Error> {
        self.handle.move_keeping_order(placed);
        (self.placed, self.dpi) = (placed, dpi);
        self.surface.resize(PhysicalSize { width: placed.width() as u32, height: placed.height() as u32 }, dpi)
    }

    /// Make the window as high as the notch needs by now: tall for a card,
    /// and no taller than its words and its tile once that has closed.
    pub(super) fn fit_window(&mut self) -> Result<(), Error> {
        let placed = notch_placement(self.placed, self.dpi, self.notch.window_height());
        if placed == self.placed { Ok(()) } else { self.stand_at(placed, self.dpi) }
    }
}

impl AppState {
    /// The bar that carries the notch, by its place among the bars: the one
    /// whose middle is kept free, once it shows.
    fn notch_bar(&self) -> Option<usize> {
        let wanted = self.settings.effective.dock.shelf && !self.role.is_module();
        self.bars.iter().position(|bar| wanted && bar.shown && bar.spec.ui_spec().reserved_middle)
    }

    /// Bring the notch in line with the setting and its bar: made, moved,
    /// drawn, or taken away.
    pub(in crate::app::state) fn follow_notch(&mut self) {
        if self.render_device_lost {
            return;
        }
        let Some(index) = self.notch_bar() else {
            return self.drop_notch();
        };
        let bar = &self.bars[index];
        // Over all the bar draws, which may be more than it reserves.
        let (handle, dpi, band) = (bar.handle, bar.dpi, bar.handle.screen_bounds());
        let console = bar.spec.ui_spec().aesthetic == BarStyle::Console;
        let high = self.shelf.notch.as_ref().map_or_else(ShelfNotch::closed_window_height, |instance| instance.notch.window_height());
        let placed = notch_placement(band, dpi, high);
        let below = bar.monitor_bounds.bottom - band.top;
        if self.shelf.notch.is_none() {
            match NotchInstance::new(&self.render_device, handle, (placed, dpi), console) {
                Ok(made) => self.shelf.notch = Some(made),
                Err(error) => {
                    if !std::mem::replace(&mut self.shelf.refused, true) {
                        self.note_render_failure("the notch could not be made", &error);
                    }
                    return;
                }
            }
        }
        let Some(instance) = self.shelf.notch.as_mut() else {
            return;
        };
        instance.bar = handle;
        let mut resized = Ok(());
        if (instance.placed, instance.dpi) != (placed, dpi) || !instance.shown {
            resized = instance.stand_at(placed, dpi);
        }
        let scale = DpiScale::from_dots_per_inch(dpi);
        let band = LogicalSize { width: scale.physical_to_logical(band.width()), height: scale.physical_to_logical(band.height()) };
        instance.notch.follow_motion(self.motion_scale);
        instance.notch.follow_bar(console, band, scale.physical_to_logical(below));
        if let Err(error) = resized {
            self.note_render_failure("notch resize failed", &error);
        }
        self.show_shelf();
        self.sweep_shelf_copies();
        self.keep_notch_under_its_bar();
    }

    /// Take the notch away: its card closes, and its bar draws its own ground
    /// again first. The window its file dialog belongs to waits for that.
    fn drop_notch(&mut self) {
        self.shelf.refused = false;
        if self.shelf.notch.is_none() || self.shelf_dialog_up() {
            return;
        }
        self.close_shelf_card(true);
        self.stop_shelf_drag();
        self.lend_ground(None);
        self.shelf.notch = None;
        self.free_shelf_thumbnails();
    }

    /// The bar went into the band, or aside for a fullscreen app: the notch
    /// goes with it, right under it.
    pub(in crate::app::state) fn keep_notch_under_its_bar(&mut self) {
        let Some(instance) = self.shelf.notch.as_ref().filter(|notch| notch.shown) else {
            return;
        };
        let (notch, bar) = (instance.handle, instance.bar.bits());
        if !notch.is_right_below(bar) {
            notch.place_below(bar);
        }
    }

    /// Something opens over the screen: the notch goes back to rest.
    pub(in crate::app::state) fn fold_notch(&mut self) {
        self.close_shelf_card(false);
        self.rest_notch();
    }

    /// Whether Start, a window list or a panel is open: the notch stays at
    /// rest until it closes, wherever the pointer is.
    pub(super) fn notch_is_quiet(&self) -> bool {
        (self.start.visible && !self.start.closing) || self.flyout.visible || self.status_flyout.visible
    }

    /// A window list or a panel drew, maybe for the first time.
    pub(in crate::app::state) fn quiet_notch(&mut self) {
        if self.notch_is_quiet() {
            self.rest_notch();
        }
    }

    fn rest_notch(&mut self) {
        let closed = self.shelf.notch.as_mut().filter(|instance| !instance.notch.is_open());
        if closed.is_some_and(|instance| instance.notch.fold(Instant::now())) {
            self.draw_notch_now();
        }
    }

    /// Lie flat over one of the `maximized` windows on the notch's screen, and
    /// hang again without one.
    pub(in crate::app::state) fn flatten_notch(&mut self, maximized: &[ScreenRectangle]) {
        let Some(instance) = self.shelf.notch.as_mut() else {
            return;
        };
        let screen = self.bars.iter().find(|bar| bar.handle == instance.bar).map(|bar| bar.monitor_bounds);
        let flat = screen.is_some_and(|screen| maximized.iter().any(|window| fills(*window, screen)));
        if instance.notch.lie_flat(flat, Instant::now()) {
            self.draw_notch_now();
        }
    }
}
