//! A bar's window may be taller than the band it reserves, so what it draws
//! can rise past the band: the overhang, in pixels, on the band's side toward
//! the work area. The band is what is asked of the shell and what the work
//! area answers; the window is only where the bar draws and hears the
//! pointer. A bar with no overhang fills its band.

// -- Crate Imports --
use super::appbar::{AppbarPlacement, AppbarReservation};
use super::monitor::ScreenRectangle;
use super::window::WindowHandle;
use super::window_state::window_state_mut;
use crate::config::DockEdge;

/// The window of a bar on `edge` reserving `band`, reaching `overhang` pixels
/// past it.
pub fn window_over(edge: DockEdge, band: ScreenRectangle, overhang: i32) -> ScreenRectangle {
    match edge {
        DockEdge::Bottom => ScreenRectangle { top: band.top - overhang, ..band },
        DockEdge::Top => ScreenRectangle { bottom: band.bottom + overhang, ..band },
        DockEdge::Left => ScreenRectangle { right: band.right + overhang, ..band },
        DockEdge::Right => ScreenRectangle { left: band.left - overhang, ..band },
    }
}

/// The band under a bar's `window` on `edge`, `overhang` pixels of which reach
/// past it.
fn band_under(edge: DockEdge, window: ScreenRectangle, overhang: i32) -> ScreenRectangle {
    window_over(edge, window, -overhang)
}

impl AppbarPlacement {
    /// The bar's window when the shell grants it `band`.
    pub(super) fn window_of(&self, band: ScreenRectangle) -> ScreenRectangle {
        window_over(self.edge, band, self.overhang)
    }
}

impl AppbarReservation {
    /// The band under the bar's window where it stands now, the overhang it
    /// was last placed with taken off; a bar that hides, the band it would
    /// have.
    pub fn band(&self) -> ScreenRectangle {
        let window = WindowHandle::from_raw(self.window).screen_bounds();
        let placement = window_state_mut(self.window).and_then(|state| state.appbar);
        placement.map_or(window, |placement| band_under(placement.edge, window, placement.overhang))
    }
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::{band_under, window_over};
    use crate::config::DockEdge;
    use crate::platform::ScreenRectangle;

    const SCREEN: ScreenRectangle = ScreenRectangle { left: 1920, top: -200, right: 3840, bottom: 880 };

    #[test]
    fn a_window_reaches_past_its_band_toward_the_work_area_on_every_edge() {
        let bands = [
            (DockEdge::Bottom, ScreenRectangle { top: 792, ..SCREEN }, ScreenRectangle { top: 752, ..SCREEN }),
            (DockEdge::Top, ScreenRectangle { bottom: -112, ..SCREEN }, ScreenRectangle { bottom: -72, ..SCREEN }),
            (DockEdge::Left, ScreenRectangle { right: 2008, ..SCREEN }, ScreenRectangle { right: 2048, ..SCREEN }),
            (DockEdge::Right, ScreenRectangle { left: 3752, ..SCREEN }, ScreenRectangle { left: 3712, ..SCREEN }),
        ];
        for (edge, band, window) in bands {
            assert_eq!(window_over(edge, band, 40), window, "{edge:?}");
            assert_eq!(band_under(edge, window, 40), band, "{edge:?}: and back");
            assert_eq!(window_over(edge, band, 0), band, "{edge:?}: none fills its band");
            assert_eq!(band_under(edge, band, 0), band, "{edge:?}");
        }
    }
}
