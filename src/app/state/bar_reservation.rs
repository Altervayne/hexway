//! A bar's band and its window over it. The band is what the bar reserves,
//! what the work area answers and what other surfaces stand off; the window
//! may reach past it toward the work area, by the overhang its spec asks, so
//! only a pointer or a place in the bar's own frame is read against the
//! window. Such a window takes the pointer only where the bar draws, so a
//! click in the overhang or well beside a dock's plate reaches what lies
//! under it.

// -- Std Imports --
use std::time::Instant;

// -- Crate Imports --
use super::bar_instance::BarInstance;
use super::bar_spec::BarSpec;
use super::placement::docked_placement;
use super::pop_out::{pop_band, region_to_edge};
use crate::config::DockEdge;
use crate::error::Error;
use crate::platform::{PhysicalSize, PopOutRefusal, ScreenRectangle};
use crate::render::{DpiScale, LogicalRect};

/// The band a bar of `spec` asks for on `monitor_bounds` at `dpi`, before any
/// other bar moves it, and how far its window reaches past it, in pixels.
pub(super) fn band_on(spec: &BarSpec, monitor_bounds: ScreenRectangle, dpi: u32) -> (ScreenRectangle, i32) {
    let scale = DpiScale::from_dots_per_inch(dpi);
    let thickness = scale.logical_to_physical(spec.band_thickness_logical);
    let overhang = scale.logical_to_physical(spec.ui_spec().overhang());
    (docked_placement(monitor_bounds, spec.edge, thickness), overhang)
}

/// What is left of a bar's window on `edge`, whose surface draws at a DPI and
/// a size (`frame`) in `reach`; `None`, the whole of it, when it fills its band.
fn rest_region(
    edge: DockEdge,
    reach: Option<&[LogicalRect]>,
    (dpi, size): (u32, PhysicalSize),
) -> Option<Vec<ScreenRectangle>> {
    let (size, scale) = ((size.width as i32, size.height as i32), DpiScale::from_dots_per_inch(dpi));
    // On the pixels the parts are drawn on, whose size is rounded apart from
    // their place.
    let drawn = |reach: &[LogicalRect]| reach.iter().map(|part| scale.snap_rect(*part)).collect::<Vec<_>>();
    reach.map(|reach| never_empty(region_to_edge(edge, &drawn(reach), size, scale), size))
}

/// `parts` of a bar's window `width` by `height`, or its middle pixel when they
/// hold none: a window whose region is empty is never asked to paint, so a bar
/// with nothing on it would not draw what comes to it next.
pub(super) fn never_empty(parts: Vec<ScreenRectangle>, (width, height): (i32, i32)) -> Vec<ScreenRectangle> {
    if parts.iter().any(|part| part.width() > 0 && part.height() > 0) {
        return parts;
    }
    let (left, top) = (width / 2, height / 2);
    vec![ScreenRectangle { left, top, right: left + 1, bottom: top + 1 }]
}

impl BarInstance {
    /// The band the bar reserves, or would where it hides: its window without
    /// the overhang.
    pub(super) fn band(&self) -> ScreenRectangle {
        self.appbar_reservation.band()
    }

    /// Re-derive the placement from `monitor_bounds` at `dpi`, re-assert the
    /// reservation, and size the surface from the window it returns. The
    /// re-assert's `SetWindowPos` fires a nested `WM_SIZE` that the re-entrancy
    /// guard drops, so the returned rectangle is the only size that arrives.
    /// `dpi` is the window's own: the stored `dpi` is the scale the reservation
    /// was negotiated at. The edge goes with every re-assert, so a new edge
    /// moves the bar on the same registration.
    pub(super) fn reassert_at(
        &mut self,
        monitor_bounds: ScreenRectangle,
        dpi: u32,
    ) -> Result<(), Error> {
        let (placement, overhang) = band_on(&self.spec, monitor_bounds, dpi);
        let popped = self.pop_placement(placement, monitor_bounds);
        self.monitor_bounds = monitor_bounds;
        self.dpi = dpi;
        if self.appbar_reservation.is_popped_out()
            && let Ok(window) = self
                .appbar_reservation
                .pop_out(self.spec.edge, popped, overhang, monitor_bounds)
        {
            return self.resize_surface_to(window);
        }
        let window = self.appbar_reservation.reassert(self.spec.edge, placement, overhang);
        self.resize_surface_to(window)
    }

    /// Hide on the edge of the screen `monitor_bounds` at `dpi`, reserving
    /// nothing, or say why the bar stays visible.
    pub(super) fn pop_out_at(
        &mut self,
        monitor_bounds: ScreenRectangle,
        dpi: u32,
    ) -> Result<Result<(), PopOutRefusal>, Error> {
        let (placement, overhang) = band_on(&self.spec, monitor_bounds, dpi);
        let popped = self.pop_placement(placement, monitor_bounds);
        self.monitor_bounds = monitor_bounds;
        self.dpi = dpi;
        let window = match self
            .appbar_reservation
            .pop_out(self.spec.edge, popped, overhang, monitor_bounds)
        {
            Ok(window) => window,
            Err(refusal) => return Ok(Err(refusal)),
        };
        self.resize_surface_to(window)?;
        Ok(Ok(()))
    }

    /// Reserve the band again on the screen `monitor_bounds` at `dpi`.
    pub(super) fn stay_out_at(&mut self, monitor_bounds: ScreenRectangle, dpi: u32) -> Result<(), Error> {
        let (placement, overhang) = band_on(&self.spec, monitor_bounds, dpi);
        let window = self.appbar_reservation.stay_out(self.spec.edge, placement, overhang);
        self.monitor_bounds = monitor_bounds;
        self.dpi = dpi;
        self.resize_surface_to(window)
    }

    /// The band `placement` as a popped-out bar spans it, clear of the other
    /// appbars along its edge.
    fn pop_placement(&self, placement: ScreenRectangle, monitor_bounds: ScreenRectangle) -> ScreenRectangle {
        pop_band(placement, self.spec.edge, monitor_bounds, self.handle.monitor_work_area())
    }

    /// Register the bar again with a restarted shell and size the surface from
    /// the window the re-assert returns, for the same reason as `reassert_at`.
    pub(super) fn renew(&mut self) -> Result<(), Error> {
        let window = self.appbar_reservation.renew()?;
        self.resize_surface_to(window)
    }

    fn resize_surface_to(&mut self, window: ScreenRectangle) -> Result<(), Error> {
        let physical_size = PhysicalSize {
            width: window.width() as u32,
            height: window.height() as u32,
        };
        self.surface.resize(physical_size, self.dpi)?;
        Ok(())
    }

    /// After a frame of a bar that stays visible: its window is cut to where it
    /// now draws, at the scale its surface drew at, which the bar's own follows
    /// late while the displays settle. One that pops out has its own parts.
    pub(super) fn follow_rest_region(&mut self) {
        if self.pop.is_some() {
            return;
        }
        let reach = self.bar.drawn_reach(Instant::now());
        let region = rest_region(self.spec.edge, reach.as_deref(), self.surface.scale_and_size());
        if self.rest_region == region {
            return;
        }
        match &region {
            Some(parts) => self.handle.set_hit_region(parts),
            None => self.handle.clear_hit_region(),
        }
        self.rest_region = region;
    }

    /// The bar stops hiding: its whole window takes the pointer until its next
    /// frame.
    pub(super) fn leave_pop_region(&mut self) {
        self.handle.clear_hit_region();
        self.rest_region = None;
    }
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::{never_empty, rest_region};
    use crate::config::DockEdge;
    use crate::platform::{PhysicalSize, ScreenRectangle};
    use crate::render::{DpiScale, LogicalRect};

    fn frame(dpi: u32, width: i32, height: i32) -> (u32, PhysicalSize) {
        (dpi, PhysicalSize { width: width as u32, height: height as u32 })
    }

    /// A plate with its shadow, and the whole band, under an overhang of 40.
    const PLATE: LogicalRect = LogicalRect { left: 648.0, top: 40.0, right: 1272.0, bottom: 128.0 };
    const BAND: LogicalRect = LogicalRect { left: 0.0, top: 40.0, right: 1920.0, bottom: 128.0 };

    #[test]
    fn a_click_in_the_overhang_or_past_the_plate_s_shadow_falls_through_at_every_scale() {
        for dots in [96, 120, 144, 168, 192] {
            let scale = DpiScale::from_dots_per_inch(dots);
            let pixels = |logical: f32| scale.logical_to_physical(logical);
            let (width, height) = (pixels(1920.0), pixels(128.0));
            let region = |reach: LogicalRect| rest_region(DockEdge::Bottom, Some(&[reach]), frame(dots, width, height));
            let plate = ScreenRectangle { left: pixels(648.0), top: pixels(40.0), right: pixels(1272.0), bottom: height };
            assert_eq!(region(PLATE), Some(vec![plate]), "{dots}: down to the screen's edge");
            let band = ScreenRectangle { left: 0, top: pixels(40.0), right: width, bottom: height };
            assert_eq!(region(BAND), Some(vec![band]), "{dots}: the overhang stays out while something runs along the band");
        }
    }

    #[test]
    fn a_part_between_two_pixels_keeps_every_pixel_it_is_drawn_on() {
        // Drawn from 1477, 71 pixels wide, whichever way its right edge rounds.
        let icon = LogicalRect { left: 1476.7, top: 35.3, right: 1547.44, bottom: 106.0 };
        let kept = rest_region(DockEdge::Bottom, Some(&[icon]), frame(96, 1920, 128)).expect("a region");
        assert_eq!((kept[0].left, kept[0].top, kept[0].right), (1477, 35, 1548));
    }

    #[test]
    fn a_bar_filling_its_band_keeps_its_whole_window_and_an_empty_dock_one_pixel_to_paint_from() {
        assert_eq!(rest_region(DockEdge::Bottom, None, frame(96, 1920, 48)), None);
        let pixel = ScreenRectangle { left: 960, top: 64, right: 961, bottom: 65 };
        let empty = rest_region(DockEdge::Bottom, Some(&[]), frame(96, 1920, 128));
        assert_eq!(empty, Some(vec![pixel]), "in the band, away from every screen edge");
        let nothing = ScreenRectangle { left: 5, top: 5, right: 5, bottom: 9 };
        assert_eq!(never_empty(vec![nothing], (1920, 128)), [pixel], "a part without a pixel is none");
        let row = ScreenRectangle { left: 0, top: 127, right: 1920, bottom: 128 };
        assert_eq!(never_empty(vec![row], (1920, 128)), [row]);
    }

    #[test]
    fn the_cut_takes_the_scale_the_surface_drew_at_and_not_the_one_the_bar_kept() {
        // Drawn at 150 percent while the bar still holds 100.
        let cut = rest_region(DockEdge::Bottom, Some(&[PLATE]), frame(144, 2880, 192));
        assert_eq!(cut, Some(vec![ScreenRectangle { left: 972, top: 60, right: 1908, bottom: 192 }]));
        let source = include_str!("bar_reservation.rs");
        let follow = &source[source.find("fn follow_rest_region(").expect("the cut")..];
        let follow = &follow[..follow.find("\n    }\n").expect("its end")];
        assert!(follow.contains("self.surface.scale_and_size()") && !follow.contains("self.dpi"), "{follow}");
    }
}
