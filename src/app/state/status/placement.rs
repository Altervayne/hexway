//! Where a status panel goes, in physical screen pixels: on the bar's inner
//! side, against the band on a docked bar and 8 DIP off the island on
//! islands (the anchor already stands that far off). Along a horizontal bar
//! it is centred on the element; beside a vertical bar its start lines up
//! with the element's, or its end with the element's end when it would run
//! off the screen. The window adds the shadow's margin on every side but a
//! docked bar's, and stays inside the work area. The volume popup stands
//! off the bar's inner side, centred on the volume's glyph. A tray icon's
//! balloon banner stands at the bar's end corner, older ones further off.

// -- Crate Imports --
use crate::config::DockEdge;
use crate::platform::ScreenRectangle;

/// The window around a panel, and the seam's centre along the panel's flush
/// side from the panel's own start, both in physical pixels.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct PanelPlacement {
    pub(super) window: ScreenRectangle,
    pub(super) seam: Option<i32>,
}

/// The margins around the panel, per side, in physical pixels.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct Margins {
    pub(super) left: i32,
    pub(super) top: i32,
    pub(super) right: i32,
    pub(super) bottom: i32,
}

/// A panel of `(width, height)` opened from `element` on a bar docked on
/// `edge`, against `anchor` (the band, or the island and its gap), its window
/// widened by `margins`, inside `work_area`.
pub(super) fn panel_placement(
    edge: DockEdge,
    anchor: ScreenRectangle,
    element: ScreenRectangle,
    (width, height): (i32, i32),
    margins: Margins,
    work_area: ScreenRectangle,
) -> PanelPlacement {
    let clamp = |start: i32, length: i32, low: i32, high: i32| start.clamp(low, (high - length).max(low));
    let window_width = width + margins.left + margins.right;
    let window_height = height + margins.top + margins.bottom;
    let (panel_left, panel_top) = match edge {
        DockEdge::Bottom | DockEdge::Top => {
            let center = (element.left + element.right) / 2;
            let window_left = clamp(
                center - width / 2 - margins.left,
                window_width,
                work_area.left,
                work_area.right,
            );
            let top = if edge == DockEdge::Bottom { anchor.top - height } else { anchor.bottom };
            (window_left + margins.left, top)
        }
        DockEdge::Left | DockEdge::Right => {
            let mut top = element.top;
            if top + height + margins.bottom > work_area.bottom {
                top = element.bottom - height;
            }
            let window_top = clamp(top - margins.top, window_height, work_area.top, work_area.bottom);
            let left = if edge == DockEdge::Left { anchor.right } else { anchor.left - width };
            (left, window_top + margins.top)
        }
    };
    let window = ScreenRectangle {
        left: panel_left - margins.left,
        top: panel_top - margins.top,
        right: panel_left + width + margins.right,
        bottom: panel_top + height + margins.bottom,
    };
    let seam = match edge {
        DockEdge::Bottom | DockEdge::Top => (element.left + element.right) / 2 - panel_left,
        DockEdge::Left | DockEdge::Right => (element.top + element.bottom) / 2 - panel_top,
    };
    PanelPlacement {
        window,
        seam: Some(seam),
    }
}

/// The tray's hidden icons' face, of `(width, height)`: centred on
/// `element` (the chevron) along the bar, horizontally on a top or bottom
/// bar and vertically on a side bar, against `anchor` across it, its window
/// held inside `work_area`, which leaves the panel its margin to spare.
pub(super) fn centred_panel_placement(
    edge: DockEdge,
    anchor: ScreenRectangle,
    element: ScreenRectangle,
    (width, height): (i32, i32),
    margins: Margins,
    work_area: ScreenRectangle,
) -> PanelPlacement {
    if matches!(edge, DockEdge::Bottom | DockEdge::Top) {
        return panel_placement(edge, anchor, element, (width, height), margins, work_area);
    }
    let window_height = height + margins.top + margins.bottom;
    let centre = (element.top + element.bottom) / 2;
    let high = (work_area.bottom - window_height).max(work_area.top);
    let window_top = (centre - height / 2 - margins.top).clamp(work_area.top, high);
    let panel_top = window_top + margins.top;
    let left = if edge == DockEdge::Left { anchor.right } else { anchor.left - width };
    PanelPlacement {
        window: ScreenRectangle {
            left: left - margins.left,
            top: window_top,
            right: left + width + margins.right,
            bottom: panel_top + height + margins.bottom,
        },
        seam: Some(centre - panel_top),
    }
}

/// Where the popup of `size` stands by `anchor` on a bar docked on `edge`:
/// off the bar's inner side, centred on the anchor along the bar.
pub(super) fn volume_chip_placement(edge: DockEdge, bar: ScreenRectangle, anchor: ScreenRectangle, (width, height): (i32, i32), off: i32) -> ScreenRectangle {
    let (left, top) = match edge {
        DockEdge::Bottom => ((anchor.left + anchor.right - width) / 2, bar.top - off - height),
        DockEdge::Top => ((anchor.left + anchor.right - width) / 2, bar.bottom + off),
        DockEdge::Left => (bar.right + off, (anchor.top + anchor.bottom - height) / 2),
        DockEdge::Right => (bar.left - off - width, (anchor.top + anchor.bottom - height) / 2),
    };
    ScreenRectangle {
        left,
        top,
        right: left + width,
        bottom: top + height,
    }
}

/// Where the hover card's window of `size` stands by `anchor` on a bar on
/// `edge`: the window, which carries `margin` around the panel on every
/// side, puts the panel `off` from the bar's inner side, centred on the
/// anchor along the bar and held inside `work_area` along it.
pub(super) fn card_placement(
    (edge, bar, anchor): (DockEdge, ScreenRectangle, ScreenRectangle),
    size: (i32, i32),
    (off, margin): (i32, i32),
    work_area: ScreenRectangle,
) -> ScreenRectangle {
    let placed = volume_chip_placement(edge, bar, anchor, size, off - margin);
    let (width, height) = size;
    match edge {
        DockEdge::Bottom | DockEdge::Top => {
            let left = placed.left.min(work_area.right - width).max(work_area.left);
            ScreenRectangle { left, right: left + width, ..placed }
        }
        DockEdge::Left | DockEdge::Right => {
            let top = placed.top.min(work_area.bottom - height).max(work_area.top);
            ScreenRectangle { top, bottom: top + height, ..placed }
        }
    }
}

/// Where a banner window of `size` goes on a bar at `edge` filling `bar`,
/// `stacked` pixels further from it than the first: at the bar's end corner,
/// off its inner edge, held inside `work_area`.
pub(in crate::app::state) fn banner_placement(
    (edge, bar, work_area): (DockEdge, ScreenRectangle, ScreenRectangle),
    (width, height): (i32, i32),
    (gap, stacked): (i32, i32),
) -> ScreenRectangle {
    let end_x = bar.right.min(work_area.right) - gap;
    let end_y = bar.bottom.min(work_area.bottom) - gap;
    let (left, top) = match edge {
        DockEdge::Bottom => (end_x - width, bar.top - gap - stacked - height),
        DockEdge::Top => (end_x - width, bar.bottom + gap + stacked),
        DockEdge::Left => (bar.right + gap, end_y - stacked - height),
        DockEdge::Right => (bar.left - gap - width, end_y - stacked - height),
    };
    let left = left.min(work_area.right - width).max(work_area.left);
    let top = top.min(work_area.bottom - height).max(work_area.top);
    ScreenRectangle { left, top, right: left + width, bottom: top + height }
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::{Margins, banner_placement, card_placement, centred_panel_placement, panel_placement, volume_chip_placement};
    use crate::app::state::bar_stand::{above_band, stand_on};
    use crate::app::state::chip_place::clear_of_chip;
    use crate::config::DockEdge;
    use crate::platform::ScreenRectangle;

    fn rectangle(left: i32, top: i32, right: i32, bottom: i32) -> ScreenRectangle {
        ScreenRectangle {
            left,
            top,
            right,
            bottom,
        }
    }

    const FLUSH_BOTTOM: Margins = Margins {
        left: 8,
        top: 8,
        right: 8,
        bottom: 0,
    };

    #[test]
    fn a_docked_panel_sits_on_the_band_centred_on_its_element() {
        let band = rectangle(0, 1032, 1920, 1080);
        let clock = rectangle(1800, 1032, 1880, 1080);
        let work = rectangle(0, 0, 1920, 1032);
        let placed = panel_placement(DockEdge::Bottom, band, clock, (336, 404), FLUSH_BOTTOM, work);
        // Centred on 1840 would run off the right edge: held inside.
        assert_eq!(placed.window, rectangle(1568, 620, 1920, 1032));
        assert_eq!(placed.seam, Some(1840 - 1576));
        let middle = rectangle(900, 1032, 980, 1080);
        let centred = panel_placement(DockEdge::Bottom, band, middle, (336, 404), FLUSH_BOTTOM, work);
        assert_eq!((centred.window.left, centred.seam), (764, Some(168)));
    }

    #[test]
    fn over_a_dock_a_panel_stands_off_the_plate_and_clear_of_the_chip() {
        let (work, margin) = (rectangle(0, 32, 1920, 992), Margins { left: 8, top: 8, right: 8, bottom: 8 });
        let stand = stand_on(rectangle(0, 992, 1920, 1080), work, 9);
        let button = rectangle(900, stand.bounds.top - 8, 956, 1072);
        let placed = panel_placement(DockEdge::Bottom, button, button, (300, 400), margin, stand.work_area).window;
        assert_eq!(placed.bottom - margin.bottom, 993, "8 over the plate at 1001");
        let chip = rectangle(800, 901, 1000, 1001);
        let past = clear_of_chip(DockEdge::Bottom, placed, Some(chip), stand.work_area);
        assert_eq!(past.bottom, chip.top, "off the plate past the chip");
        let tall = stand.work_area.height() - work.height();
        assert_eq!(tall, 9, "the room down to the plate is the panel's to fill");
    }

    #[test]
    fn over_a_dock_that_hides_every_card_panel_and_banner_ends_above_its_plate() {
        // At 100 and 150 percent on a screen 1024 by 768, the plate 9 DIPs in.
        for (band_top, inset, margin) in [(680, 9, 8), (636, 14, 12)] {
            let band = rectangle(0, band_top, 1024, 768);
            let stand = stand_on(band, above_band(rectangle(0, 48, 1024, 768), band), inset);
            let plate = band_top + inset;
            let margins = Margins { left: margin, top: margin, right: margin, bottom: margin };
            for left in [0, 480, 960] {
                let icon = rectangle(left, plate - 8, left + 56, 760);
                for height in [200, 2000] {
                    let size = (300, height.min(stand.work_area.height()));
                    let panel = panel_placement(DockEdge::Bottom, icon, icon, size, margins, stand.work_area).window;
                    let centred = centred_panel_placement(DockEdge::Bottom, icon, icon, size, margins, stand.work_area).window;
                    let card = card_placement((DockEdge::Bottom, stand.bounds, icon), size, (margin, margin), stand.work_area);
                    let banner = banner_placement((DockEdge::Bottom, band, stand.work_area), size, (0, 0));
                    for placed in [panel, centred, card, banner] {
                        assert!(placed.bottom - margin <= plate, "{band_top} {left} {height}: {placed:?}");
                    }
                }
            }
        }
    }

    #[test]
    fn a_top_panel_hangs_below_and_a_side_panel_lines_up_with_its_element() {
        let band = rectangle(0, 0, 1920, 48);
        let clock = rectangle(1800, 0, 1880, 48);
        let work = rectangle(0, 48, 1920, 1080);
        let flush_top = Margins {
            top: 0,
            bottom: 8,
            ..FLUSH_BOTTOM
        };
        let placed = panel_placement(DockEdge::Top, band, clock, (336, 404), flush_top, work);
        assert_eq!((placed.window.top, placed.window.bottom), (48, 460));
        let side = rectangle(0, 0, 56, 1080);
        let work = rectangle(56, 0, 1920, 1080);
        let flush_left = Margins {
            left: 0,
            bottom: 8,
            ..FLUSH_BOTTOM
        };
        let low = rectangle(0, 1000, 56, 1052);
        let placed = panel_placement(DockEdge::Left, side, low, (336, 404), flush_left, work);
        assert_eq!(placed.window.left, 56);
        assert_eq!(placed.window.bottom - 8, 1052, "its end lines up with the element's end");
        let high = rectangle(0, 100, 56, 152);
        let placed = panel_placement(DockEdge::Left, side, high, (336, 404), flush_left, work);
        assert_eq!(placed.window.top + 8, 100, "its start lines up with the element's start");
        let fits_exactly = rectangle(0, 668, 56, 720);
        let placed = panel_placement(DockEdge::Left, side, fits_exactly, (336, 404), flush_left, work);
        assert_eq!(placed.window.top + 8, 668, "a panel that just fits keeps to the start");
        assert_eq!(placed.window.bottom, 1080);
    }

    #[test]
    fn the_hidden_icons_face_is_centred_on_its_chevron_on_every_edge_and_clamped_at_both_ends() {
        let face = (232, 220);
        let bottom = rectangle(0, 1032, 1920, 1080);
        let work = rectangle(0, 0, 1920, 1032);
        let chevron = rectangle(1500, 1036, 1532, 1076);
        let placed = centred_panel_placement(DockEdge::Bottom, bottom, chevron, face, FLUSH_BOTTOM, work);
        assert_eq!((placed.window.left + 8 + 116, placed.window.bottom), (1516, 1032), "centred on the chevron, on the band");
        assert_eq!(placed.seam, Some(116), "the seam under the chevron");
        let at_start = rectangle(10, 1036, 42, 1076);
        let clamped = centred_panel_placement(DockEdge::Bottom, bottom, at_start, face, FLUSH_BOTTOM, work);
        assert_eq!(clamped.window.left, 0, "held in, the panel 8 inside");
        assert_eq!(clamped.seam, Some(26 - 8), "the seam stays under the chevron");
        let at_end = rectangle(1880, 1036, 1912, 1076);
        assert_eq!(centred_panel_placement(DockEdge::Bottom, bottom, at_end, face, FLUSH_BOTTOM, work).window.right, 1920);
        let top = rectangle(0, 0, 1920, 48);
        let flush_top = Margins { top: 0, bottom: 8, ..FLUSH_BOTTOM };
        let placed = centred_panel_placement(DockEdge::Top, top, rectangle(900, 4, 932, 44), face, flush_top, rectangle(0, 48, 1920, 1080));
        assert_eq!((placed.window.top, placed.window.left + 8 + 116), (48, 916));
        let left = rectangle(0, 0, 56, 1080);
        let flush_left = Margins { left: 0, bottom: 8, ..FLUSH_BOTTOM };
        let side_work = rectangle(56, 0, 1920, 1080);
        let cell = rectangle(8, 600, 48, 628);
        let placed = centred_panel_placement(DockEdge::Left, left, cell, face, flush_left, side_work);
        assert_eq!((placed.window.left, placed.window.top + 8 + 110), (56, 614), "centred vertically beside the bar");
        assert_eq!(placed.seam, Some(110));
        let low = rectangle(8, 1050, 48, 1078);
        let placed = centred_panel_placement(DockEdge::Left, left, low, face, flush_left, side_work);
        assert_eq!(placed.window.bottom, 1080, "clamped at the screen's end");
        let high = rectangle(8, 2, 48, 30);
        assert_eq!(centred_panel_placement(DockEdge::Left, left, high, face, flush_left, side_work).window.top, 0);
        let right = rectangle(1864, 0, 1920, 1080);
        let flush_right = Margins { right: 0, left: 8, ..FLUSH_BOTTOM };
        let placed = centred_panel_placement(DockEdge::Right, right, cell, face, flush_right, rectangle(0, 0, 1864, 1080));
        assert_eq!(placed.window.right, 1864, "flush against a right bar");
    }

    #[test]
    fn the_popup_stands_off_the_bar_centred_on_its_anchor() {
        let bar = rectangle(0, 1032, 1920, 1080);
        let glyph = rectangle(1700, 1046, 1720, 1066);
        assert_eq!(volume_chip_placement(DockEdge::Bottom, bar, glyph, (36, 28), 8), rectangle(1692, 996, 1728, 1024));
        let top = rectangle(0, 0, 1920, 48);
        assert_eq!(volume_chip_placement(DockEdge::Top, top, glyph, (36, 28), 8).top, 56);
        let left = rectangle(0, 0, 56, 1080);
        let side_glyph = rectangle(18, 900, 38, 920);
        assert_eq!(volume_chip_placement(DockEdge::Left, left, side_glyph, (36, 28), 8), rectangle(64, 896, 100, 924));
        let right = rectangle(1864, 0, 1920, 1080);
        assert_eq!(volume_chip_placement(DockEdge::Right, right, side_glyph, (36, 28), 8).right, 1856);
    }

    #[test]
    fn a_card_stands_off_the_bar_on_every_edge_and_inside_the_work_area() {
        let size = (136, 44);
        let bottom = rectangle(0, 1032, 1920, 1080);
        let work = rectangle(0, 0, 1920, 1032);
        let clock = rectangle(1800, 1036, 1880, 1076);
        let placed = card_placement((DockEdge::Bottom, bottom, clock), size, (8, 8), work);
        assert_eq!(placed, rectangle(1772, 988, 1908, 1032), "the panel 8 above the band, the margin under it");
        let corner = rectangle(1900, 1036, 1916, 1076);
        assert_eq!(card_placement((DockEdge::Bottom, bottom, corner), size, (8, 8), work).right, 1920, "held in");
        let top = rectangle(0, 0, 1920, 48);
        let at_start = rectangle(4, 4, 20, 44);
        let placed = card_placement((DockEdge::Top, top, at_start), size, (8, 8), rectangle(0, 48, 1920, 1080));
        assert_eq!((placed.left, placed.top), (0, 48));
        let left = rectangle(0, 0, 56, 1080);
        let cell = rectangle(8, 1060, 48, 1076);
        let placed = card_placement((DockEdge::Left, left, cell), size, (8, 8), rectangle(56, 0, 1920, 1080));
        assert_eq!((placed.left, placed.bottom), (56, 1080));
        let right = rectangle(1864, 0, 1920, 1080);
        let placed = card_placement((DockEdge::Right, right, cell), size, (8, 8), rectangle(0, 0, 1864, 1080));
        assert_eq!(placed.right, 1864);
    }

    #[test]
    fn a_banner_sits_at_the_bar_s_end_corner_off_its_inner_edge_on_every_edge() {
        let size = (376, 128);
        let bottom = banner_placement((DockEdge::Bottom, rectangle(0, 1032, 1920, 1080), rectangle(0, 0, 1920, 1032)), size, (0, 0));
        assert_eq!(bottom, rectangle(1544, 904, 1920, 1032), "over the bar, at its right end");
        let top = banner_placement((DockEdge::Top, rectangle(0, 0, 1920, 48), rectangle(0, 48, 1920, 1080)), size, (0, 0));
        assert_eq!(top, rectangle(1544, 48, 1920, 176), "under the bar, stacking down");
        let left = banner_placement((DockEdge::Left, rectangle(0, 0, 56, 1080), rectangle(56, 0, 1920, 1080)), size, (0, 0));
        assert_eq!(left, rectangle(56, 952, 432, 1080), "beside the bar, at its bottom");
        let right = banner_placement((DockEdge::Right, rectangle(1864, 0, 1920, 1080), rectangle(0, 0, 1864, 1080)), size, (0, 0));
        assert_eq!(right, rectangle(1488, 952, 1864, 1080));
    }

    #[test]
    fn older_banners_stack_further_from_the_bar_and_stay_on_the_screen() {
        let bar = rectangle(0, 1032, 1920, 1080);
        let work = rectangle(0, 0, 1920, 1032);
        let second = banner_placement((DockEdge::Bottom, bar, work), (376, 128), (0, 120));
        assert_eq!((second.top, second.bottom), (784, 912), "a banner's height further up");
        let far = banner_placement((DockEdge::Bottom, bar, work), (376, 128), (0, 2000));
        assert_eq!(far.top, 0, "held inside the work area");
        let top_bar = banner_placement((DockEdge::Top, rectangle(0, 0, 1920, 48), rectangle(0, 48, 1920, 1080)), (376, 128), (0, 120));
        assert_eq!(top_bar.top, 168, "down from a top bar");
    }
}
