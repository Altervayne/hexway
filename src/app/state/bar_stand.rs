//! What surfaces opened from a bar stand off, in screen pixels: the bar's
//! band, or for a dock its plate, which begins below the band's top. The work
//! area ends at the band, so for a dock it is given down to the plate,
//! else a surface would be held off it. The plate of a dock that spreads out
//! floats a little over its band, and what opens stands off it there too. A
//! dock that hides reserves nothing,
//! so its work area is cut first to where its band would end it: what opens
//! from it stands where it would if the dock stayed. What opens from another
//! bar of its screen, or from a key, keeps off it the same way while it is out,
//! and has the whole area while it is away.

// -- Crate Imports --
use super::bar_instance::BarInstance;
use crate::config::BarPart;
use crate::platform::ScreenRectangle;
use crate::render::{DpiScale, LogicalRect};

/// A bar's outline and the work area beside it, for placing a surface.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct BarStand {
    pub(super) bounds: ScreenRectangle,
    pub(super) work_area: ScreenRectangle,
}

/// The stand of a bar whose band is `bounds` and whose ground begins `inset`
/// pixels under its top, or over it below zero; a bar filling its band has none
/// and keeps both.
pub(super) fn stand_on(bounds: ScreenRectangle, work_area: ScreenRectangle, inset: i32) -> BarStand {
    let top = bounds.top + inset;
    let bottom = if inset > 0 && work_area.bottom == bounds.top { top } else { work_area.bottom };
    BarStand { bounds: ScreenRectangle { top, ..bounds }, work_area: ScreenRectangle { bottom, ..work_area } }
}

/// `work_area` as a dock's `band` at the foot of its screen would leave it.
pub(super) fn above_band(work_area: ScreenRectangle, band: ScreenRectangle) -> ScreenRectangle {
    ScreenRectangle { bottom: work_area.bottom.min(band.top), ..work_area }
}

/// `work_area` less the band of each of `docks`, a dock that hides, that is out.
pub(super) fn above_docks(work_area: ScreenRectangle, docks: impl Iterator<Item = (ScreenRectangle, bool)>) -> ScreenRectangle {
    docks.filter(|(_, out)| *out).fold(work_area, |left, (band, _)| above_band(left, band))
}

/// `work_area`, the one of `screen`, less the band of a dock that hides and is
/// out there now, and the plate of one that floats over its band.
pub(super) fn clear_of_docks(bars: &[BarInstance], screen: ScreenRectangle, work_area: ScreenRectangle) -> ScreenRectangle {
    let docks = bars.iter().filter(|bar| bar.monitor_bounds == screen && bar.spec.part == BarPart::Dock);
    let taken = docks.filter_map(|bar| match &bar.pop {
        Some(pop) => Some((bar.band(), pop.dock_is_out()?)),
        None => Some((bar.on_ground(), true)),
    });
    above_docks(work_area, taken)
}

/// How far under the top of its `band` a bar's ground begins, `ground` pixels
/// under the top of its `window`; below zero where it begins over the band.
/// None before the first frame, whose ground is at zero.
pub(super) fn inset_in_band(window: ScreenRectangle, band: ScreenRectangle, ground: i32) -> i32 {
    if ground == 0 { 0 } else { window.top + ground - band.top }
}

impl BarInstance {
    /// The work area beside this bar, a dock's band left out of it whether the
    /// dock reserves it or hides.
    pub(super) fn work_area_beside(&self) -> ScreenRectangle {
        let work_area = self.handle.monitor_work_area().unwrap_or(self.monitor_bounds);
        let hides = self.spec.part == BarPart::Dock && self.appbar_reservation.is_popped_out();
        if hides { above_band(work_area, self.band()) } else { work_area }
    }

    /// What a surface opened from this bar stands off, from its last frame.
    pub(super) fn stand(&self) -> BarStand {
        stand_on(self.band(), self.work_area_beside(), self.inset())
    }

    /// How far under its band's top the bar's ground begins, in pixels.
    fn inset(&self) -> i32 {
        let ground = DpiScale::from_dots_per_inch(self.dpi).logical_to_physical(self.bar.ground_inset());
        inset_in_band(self.handle.screen_bounds(), self.band(), ground)
    }

    /// The bar's band from the top of its ground.
    fn on_ground(&self) -> ScreenRectangle {
        let band = self.band();
        ScreenRectangle { top: band.top + self.inset(), ..band }
    }

    /// The same among the `bars` of every screen, for a surface tall enough to
    /// reach a dock that is out on this bar's screen: held off that dock too.
    pub(super) fn stand_among(&self, bars: &[BarInstance]) -> BarStand {
        let stand = self.stand();
        if self.spec.part == BarPart::Dock {
            return stand;
        }
        BarStand { work_area: clear_of_docks(bars, self.monitor_bounds, stand.work_area), ..stand }
    }

    /// The stand of a surface that opens over `element`, in the bar's DIPs, and
    /// follows it as it shows: a dock's icon grown past the plate holds it off.
    pub(super) fn stand_over(&self, element: LogicalRect) -> BarStand {
        let stand = self.stand();
        if self.spec.part != BarPart::Dock {
            return stand;
        }
        let top = self.handle.screen_bounds().top + DpiScale::from_dots_per_inch(self.dpi).logical_to_physical(element.top);
        BarStand { bounds: ScreenRectangle { top: top.min(stand.bounds.top), ..stand.bounds }, ..stand }
    }
}
