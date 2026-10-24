//! A hive card's miniature: each connected screen in true proportion, laid
//! out by the screen map, and every member of the hive in the zone its
//! arrangement gives it. An open member on this desktop shows its window live
//! in its zone, its shape kept, 2 in from the zone's edge so the lead's
//! outline never touches it; a minimized one shows DWM's image of it from
//! when it minimized. DWM composes those thumbnails outside our drawing, so
//! every screen and zone is painted around their holes, and a live zone
//! carries no title (its member's row names it). A closed member, one on
//! another desktop, or one with no thumbnail keeps the plain plate: open ones
//! show their title where the zone has room, closed ones are dimmed, and the
//! one in front is outlined.

// -- Crate Imports --
use super::cards::thumbnail_fit;
use super::flyout::WindowFlyout;
use super::rows::FlyoutRow;
use super::thumbnail_holes::{bands_outside, overlaps};
use crate::config::{BarStyle, ScreenBox};
use crate::render::theme::Palette;
use crate::render::{
    DpiScale, Error as RenderError, Fill, LogicalRect, RenderContext, Shape, TextAlignment,
    TextStyle,
};
use crate::ui::controls::desktop_layout;

/// The miniature's row on the card.
pub(super) const MINIATURE_ROW: f32 = 128.0;
/// The smallest zone that shows its member's title.
const TITLED_WIDTH: f32 = 72.0;
const TITLED_HEIGHT: f32 = 36.0;
/// How far past a plate the bands around a hole reach, so the plate's own
/// edges are never cut.
const BAND_REACH: f32 = 2.0;

/// What a card's miniature draws.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CardMiniature {
    /// The connected screens, as physical desktop rectangles.
    pub screens: Vec<ScreenBox>,
    pub zones: Vec<CardZone>,
}

/// One member in its zone: on the screen at `screen` in the list, in
/// ten-thousandths of it, left, top, width and height, as an arrangement
/// stores it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CardZone {
    pub screen: usize,
    pub rect: [u16; 4],
    pub title: String,
    pub open: bool,
    pub lead: bool,
    /// Its window's id while it is open on this desktop.
    pub window: Option<u64>,
}

impl WindowFlyout {
    /// The miniature row and its box, while it is in view.
    pub(super) fn miniature(&self) -> Option<(&CardMiniature, LogicalRect)> {
        self.boxes()
            .into_iter()
            .find_map(|(index, bounds)| match &self.rows[index] {
                FlyoutRow::Miniature(miniature) => Some((miniature, bounds)),
                _ => None,
            })
    }

    /// Where each open member's live thumbnail goes in its zone, by window
    /// id, in window DIPs.
    pub(super) fn zone_thumbnails(&self, scale: DpiScale) -> Vec<(u64, LogicalRect)> {
        let Some((miniature, bounds)) = self.miniature() else {
            return Vec::new();
        };
        let screens = screen_rects(bounds, miniature);
        let mut thumbnails: Vec<(u64, LogicalRect)> = Vec::new();
        for zone in &miniature.zones {
            let (Some(screen), Some(window)) = (screens.get(zone.screen), zone.window) else {
                continue;
            };
            let Some(source) = self.source_of(window) else {
                continue;
            };
            if !thumbnails.iter().any(|(shown, _)| *shown == window) {
                thumbnails.push((window, thumbnail_fit(zone_rect(*screen, zone), source, scale)));
            }
        }
        thumbnails
    }
}

/// A plate rounded on premium, square on console.
fn plate(style: BarStyle, bounds: LogicalRect, radius: f32) -> Shape {
    match style {
        BarStyle::Premium => Shape::RoundedRect { bounds, radius },
        BarStyle::Console => Shape::Rect(bounds),
    }
}

/// Each screen's rectangle in the miniature's row `bounds`.
fn screen_rects(bounds: LogicalRect, miniature: &CardMiniature) -> Vec<LogicalRect> {
    let area = LogicalRect {
        left: bounds.left + 8.0,
        right: bounds.right - 8.0,
        ..bounds
    };
    desktop_layout(&miniature.screens, area, 4.0)
}

/// `zone`'s rectangle on its `screen`, 1 in from its share of it, in whole
/// DIPs.
fn zone_rect(screen: LogicalRect, zone: &CardZone) -> LogicalRect {
    let [left, top, width, height] = zone.rect.map(|part| f32::from(part) / 10_000.0);
    LogicalRect {
        left: (screen.left + screen.width() * left + 1.0).round(),
        top: (screen.top + screen.height() * top + 1.0).round(),
        right: (screen.left + screen.width() * (left + width) - 1.0).round(),
        bottom: (screen.top + screen.height() * (top + height) - 1.0).round(),
    }
}

/// Whether a zone at `rect` shows its member's title: never over a `live`
/// thumbnail, and only where it has room.
fn shows_title(live: bool, rect: LogicalRect) -> bool {
    !live && rect.width() >= TITLED_WIDTH && rect.height() >= TITLED_HEIGHT
}

/// Run `paint` over `outer` everywhere but the `holes`: whole when none is
/// near, else once per band around them, clipped to it.
fn clear_of(
    context: &mut RenderContext<'_>,
    outer: LogicalRect,
    holes: &[LogicalRect],
    paint: &dyn Fn(&mut RenderContext<'_>) -> Result<(), RenderError>,
) -> Result<(), RenderError> {
    let reach = LogicalRect {
        left: outer.left - BAND_REACH,
        top: outer.top - BAND_REACH,
        right: outer.right + BAND_REACH,
        bottom: outer.bottom + BAND_REACH,
    };
    let near: Vec<LogicalRect> = holes.iter().copied().filter(|hole| overlaps(reach, *hole)).collect();
    if near.is_empty() {
        return paint(context);
    }
    for band in bands_outside(reach, &near) {
        context.with_clip(band, |context| paint(context))?;
    }
    Ok(())
}

/// Draw `miniature` in `bounds`, leaving the live `thumbnails` unpainted.
pub(super) fn draw_miniature(
    context: &mut RenderContext<'_>,
    (palette, style): (&Palette, BarStyle),
    bounds: LogicalRect,
    miniature: &CardMiniature,
    thumbnails: &[(u64, LogicalRect)],
) -> Result<(), RenderError> {
    let screens = screen_rects(bounds, miniature);
    let holes: Vec<LogicalRect> = thumbnails.iter().map(|(_, hole)| *hole).collect();
    for screen in &screens {
        let shape = plate(style, *screen, 6.0);
        clear_of(context, *screen, &holes, &|context: &mut RenderContext<'_>| {
            context.fill_shape(&shape, Fill::Solid(palette.surface_base))?;
            context.outline_shape(&shape, palette.stroke_strong)
        })?;
    }
    for zone in &miniature.zones {
        let Some(screen) = screens.get(zone.screen) else {
            continue;
        };
        let rect = zone_rect(*screen, zone);
        let live = zone
            .window
            .is_some_and(|window| thumbnails.iter().any(|(shown, _)| *shown == window));
        let shape = plate(style, rect, 4.0);
        let fill = if zone.open {
            palette.plate_hover
        } else {
            palette.surface_control.with_alpha(0.5)
        };
        let titled = shows_title(live, rect);
        let ink = if zone.open {
            palette.text_primary
        } else {
            palette.text_tertiary
        };
        let words = LogicalRect {
            left: rect.left + 4.0,
            right: rect.right - 4.0,
            ..rect
        };
        clear_of(context, rect, &holes, &|context: &mut RenderContext<'_>| {
            context.fill_shape(&shape, Fill::Solid(fill))?;
            if zone.lead {
                context.outline_shape(&shape, palette.text_primary)?;
            }
            if titled {
                context.draw_text(&zone.title, TextStyle::Caption, words, ink, TextAlignment::Center)?;
            }
            Ok(())
        })?;
    }
    Ok(())
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::super::cards::PreviewSource;
    use super::super::flyout::WindowFlyout;
    use super::super::rows::FlyoutRow;
    use super::super::thumbnail_holes::overlaps;
    use super::{CardMiniature, CardZone, screen_rects, shows_title, zone_rect};
    use crate::config::{BarStyle, ScreenBox};
    use crate::locale::Catalog;
    use crate::render::{DpiScale, LogicalRect, LogicalSize};

    #[test]
    fn a_zone_is_titled_only_with_room_and_never_over_a_live_thumbnail() {
        let zone = |width: f32, height: f32| {
            LogicalRect { left: 10.0, top: 10.0, right: 10.0 + width, bottom: 10.0 + height }
        };
        assert!(shows_title(false, zone(72.0, 36.0)));
        assert!(!shows_title(true, zone(200.0, 120.0)), "the title moves to the member's row");
        assert!(!shows_title(false, zone(71.0, 36.0)));
        assert!(!shows_title(false, zone(72.0, 35.0)));
    }

    fn zone(screen: usize, rect: [u16; 4], window: Option<u64>) -> CardZone {
        CardZone { screen, rect, title: "Notes".to_owned(), open: window.is_some(), lead: false, window }
    }

    fn card(zones: Vec<CardZone>) -> WindowFlyout {
        let screens = vec![
            ScreenBox { left: 0, top: 0, right: 2560, bottom: 1440 },
            ScreenBox { left: 2560, top: 200, right: 4480, bottom: 1280 },
        ];
        let rows = vec![FlyoutRow::Miniature(CardMiniature { screens, zones })];
        WindowFlyout::hive_card(rows, BarStyle::Premium, "work", Catalog::english())
    }

    fn source(width: f32, height: f32) -> PreviewSource {
        PreviewSource { size: LogicalSize { width, height }, minimized: false }
    }

    #[test]
    fn an_open_member_shows_live_in_its_zone_and_a_closed_one_keeps_its_plate() {
        let zones = vec![
            zone(0, [0, 0, 5000, 10_000], Some(7)),
            zone(0, [5000, 0, 5000, 10_000], None),
            zone(1, [0, 0, 10_000, 10_000], Some(9)),
        ];
        let mut flyout = card(zones);
        assert!(flyout.shows_previews() && !flyout.shows_cards());
        assert_eq!(flyout.previewed_windows(), [7, 9]);
        let minimized = PreviewSource { minimized: true, ..source(1280.0, 1400.0) };
        flyout.set_sources(vec![(7, minimized)], DpiScale::from_dots_per_inch(144));
        assert!(!flyout.grow_for_minimized(), "a hive card has no title rows to grow");
        assert!(!flyout.grown.words);
        let scale = DpiScale::from_dots_per_inch(144);
        let shown = flyout.thumbnails(scale);
        assert_eq!(shown.iter().map(|(id, _)| *id).collect::<Vec<_>>(), [7], "a window refused keeps its plate");
        let (miniature, bounds) = flyout.miniature().expect("in view");
        let screens = screen_rects(bounds, miniature);
        let own = zone_rect(screens[0], &miniature.zones[0]);
        let hole = shown[0].1;
        assert!(hole.left >= own.left && hole.right <= own.right && hole.top >= own.top && hole.bottom <= own.bottom);
        let neighbour = zone_rect(screens[0], &miniature.zones[1]);
        assert!(!overlaps(hole, neighbour), "a thumbnail stays in its own zone");
    }

    #[test]
    fn a_thumbnail_keeps_at_least_a_device_pixel_between_it_and_the_lead_outline() {
        for dots in [96, 120, 144, 168, 192] {
            let scale = DpiScale::from_dots_per_inch(dots);
            let pixel = scale.device_pixel();
            for rect in [[0, 0, 5000, 10_000], [3333, 0, 3334, 5000], [5000, 5000, 5000, 5000]] {
                let mut flyout = card(vec![zone(0, rect, Some(3))]);
                for size in [(1920.0, 1080.0), (600.0, 1600.0)] {
                    flyout.set_sources(vec![(3, source(size.0, size.1))], scale);
                    let (miniature, bounds) = flyout.miniature().expect("in view");
                    let outline = scale.snap_rect(zone_rect(screen_rects(bounds, miniature)[0], &miniature.zones[0]));
                    let hole = flyout.thumbnails(scale)[0].1;
                    let (inset_left, inset_top) = (hole.left - outline.left, hole.top - outline.top);
                    let (inset_right, inset_bottom) = (outline.right - hole.right, outline.bottom - hole.bottom);
                    for inset in [inset_left, inset_top, inset_right, inset_bottom] {
                        assert!(inset >= 2.0 * pixel - 0.001, "{dots} {rect:?} {inset}");
                    }
                }
            }
        }
    }
}
