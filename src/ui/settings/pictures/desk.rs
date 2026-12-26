//! A whole small desktop: the bar in its form on its edge, an app's window,
//! and over a dock the Start menu above the Start button it opens from.

// -- Crate Imports --
use super::band::Band;
use super::parts::{Look, ON_ISLAND, Style, TOP};
use super::scene::draw_scene;
use super::sketch::{Area, Sketch};
use crate::config::BarForm;
use crate::render::{Error as RenderError, LogicalPoint, LogicalRect, RenderContext};

const APP_GAP: f32 = 4.0;
/// A dock's app, how far the dock stands off the edge, and its height.
const DOCK_APP: f32 = 16.0;
const DOCK_REST: f32 = 4.0;
const DOCK_HEIGHT: f32 = DOCK_APP + 11.0;
/// How far an island stands off the edge.
const ISLAND_REST: f32 = 4.0;
/// The windows each app on a dock has open, the first one in front.
const WINDOWS: [usize; 4] = [1, 2, 0, 1];
/// A picture lower than this draws its menu at half the size.
const LEAST_FOR_MENU: f32 = 70.0;

/// A bar's thickness in the picture; one down a side has a width of its own.
fn bar_height(look: &Look) -> f32 {
    match look.thickness {
        _ if look.is_wide() => 44.0,
        _ if !look.edge().is_horizontal() => 21.0,
        thickness if thickness >= 48.0 => 19.0,
        thickness if thickness >= 40.0 => 16.0,
        _ => 13.0,
    }
}

/// Draw `look`'s desktop in `view`, with an app's window, or with the Start
/// menu of a dock.
pub(super) fn draw_desk(
    context: &mut RenderContext<'_>,
    view: LogicalRect,
    look: &Look,
    (window, menu): (bool, bool),
) -> Result<(), RenderError> {
    draw_scene(context, view)?;
    let scale = if menu && view.height() < LEAST_FOR_MENU { 0.5 } else { 1.0 };
    let (width, height) = (view.width() / scale, view.height() / scale);
    let corner = LogicalPoint { x: view.left, y: view.top };
    let mut sketch = Sketch { context, corner, scale };
    if window {
        let wide = width * 0.5;
        let top = if look.form == BarForm::Dock { 17.0 } else { 8.0 };
        let thick = bar_height(look) + if look.form == BarForm::Islands { ISLAND_REST } else { 0.0 };
        let (x, y, room, _) = Band::of(look, (width, height)).beside(thick, (0.0, 0.0));
        sketch.app_window(look, (x + (room - wide) / 2.0, y + top, wide, height - top - 32.0))?;
    }
    sketch.bar(look, (width, height))?;
    if !menu {
        return Ok(());
    }
    let wide = (width * 0.62).min(116.0);
    if look.placed.cornered {
        return sketch.start_menu(look, (3.0, TOP + 2.0, wide, (height - TOP - 36.0).min(56.0)));
    }
    let foot = DOCK_REST + DOCK_HEIGHT + 3.0;
    let high = (height - foot - 8.0).min(64.0);
    sketch.start_menu(look, ((width - wide) / 2.0, height - foot - high, wide, high))
}

impl Sketch<'_, '_> {
    /// Apps side by side from `along` the bar, their middle `up` from its
    /// edge, the first one running. On a wide bar down a side, `thick`, each
    /// has its window's name.
    fn apps(&mut self, look: &Look, band: Band, count: usize, (along, up): (f32, f32), (side, thick): (f32, f32)) -> Result<(), RenderError> {
        for index in 0..count {
            let along = along + index as f32 * (side + APP_GAP);
            if look.is_wide() {
                let (x, y, wide, high) = band.area((along, up - thick / 2.0), (side, thick));
                self.app(index, (x + 6.0, y), side)?;
                self.fill((x + side + 10.0, y + high / 2.0 - 1.0, wide - side - 16.0, 2.0), 1.0, look.palette.text_primary)?;
            } else {
                let (x, y, ..) = band.area((along, up - side / 2.0), (side, side));
                self.app(index, (x, y), side)?;
            }
        }
        let foot = if look.is_wide() { up - thick / 2.0 + 2.0 } else { up - side / 2.0 - 3.0 };
        self.running_mark(look, true, band.area((along, foot), (side, 2.0)))
    }

    fn bar(&mut self, look: &Look, size: (f32, f32)) -> Result<(), RenderError> {
        if look.form == BarForm::Dock {
            return self.dock(look, size);
        }
        let (palette, band, thick) = (&look.palette, Band::of(look, size), bar_height(look));
        let length = band.length();
        let count = match length {
            _ if band.is_side() => if look.form == BarForm::Islands { 2 } else { 3 },
            length if length < 80.0 => 2,
            length if length < 140.0 => 3,
            _ => 4,
        };
        let side = if band.is_side() { 13.0 } else { thick - 6.0 };
        let (logo, room) = if band.is_side() { (side * 0.8, side) } else { (side, side * 1.5) };
        let run = count as f32 * (side + APP_GAP) - APP_GAP;
        if look.form == BarForm::Docked {
            self.strip(look, band, thick)?;
            let group = room + 6.0 + run;
            let along = if look.is_centred() { (length - group) / 2.0 } else { 5.0 };
            self.start_mark(look, band.at(along + room / 2.0, thick / 2.0), logo)?;
            self.apps(look, band, count, (along + room + 6.0, thick / 2.0 + 1.0), (side, thick))?;
            let end = if band.is_side() { 14.0 } else { 30.0 };
            return if along + group < length - end { self.end_of(palette, band, thick / 2.0) } else { Ok(()) };
        }
        let (up, radius) = (ISLAND_REST + thick / 2.0, thick.min(21.0) * 0.4);
        let (start_wide, apps_wide) = (room + 8.0, run + 12.0);
        let apps = if look.is_centred() { (length - apps_wide) / 2.0 } else { 4.0 + start_wide + 6.0 };
        let start = apps - start_wide - 6.0;
        self.start_island(look, band.area((start, ISLAND_REST), (start_wide, thick)), radius)?;
        self.start_mark(look, band.at(start + start_wide / 2.0, up), logo * ON_ISLAND)?;
        self.plate(palette, look.style, band.area((apps, ISLAND_REST), (apps_wide, thick)), radius)?;
        self.apps(look, band, count, (apps + 6.0, up + 1.0), (side, thick))?;
        if length < 140.0 {
            return Ok(());
        }
        self.plate(palette, look.style, band.area((length - 38.0, ISLAND_REST), (34.0, thick)), radius)?;
        let (x, y) = band.at(length - 9.0, up);
        self.status(palette, x, y)
    }

    /// The dock and its top bar. Its sizes are its own: no thickness sets
    /// them.
    fn dock(&mut self, look: &Look, (width, height): (f32, f32)) -> Result<(), RenderError> {
        self.top_bar(look, width)?;
        let apps = if width < 80.0 { 2 } else if width < 140.0 { 3 } else { 4 };
        let tiles = apps + usize::from(!look.placed.cornered);
        let wide = 16.0 + tiles as f32 * (DOCK_APP + APP_GAP) - APP_GAP;
        let (left, top) = ((width - wide) / 2.0, height - DOCK_HEIGHT - DOCK_REST);
        self.plate(&look.palette, look.style, (left, top, wide, DOCK_HEIGHT), 8.0)?;
        let mut x = left + 8.0;
        if !look.placed.cornered {
            self.start_tile(look, (x, top + 5.0), DOCK_APP)?;
            x += DOCK_APP + APP_GAP;
        }
        for (index, windows) in WINDOWS.into_iter().enumerate().take(apps) {
            self.app(index, (x, top + 5.0), DOCK_APP)?;
            self.dock_marks(look, (windows, index == 0), (x, top + DOCK_APP + 7.0, DOCK_APP))?;
            x += DOCK_APP + APP_GAP;
        }
        Ok(())
    }

    /// An app's window with a few words in it.
    pub(super) fn app_window(&mut self, look: &Look, (x, y, width, height): Area) -> Result<(), RenderError> {
        let palette = &look.panel;
        let (style, radius) = if look.is_console() { (Style::Console, 0.0) } else { (Style::Premium, 5.0) };
        self.plate(palette, style, (x, y, width, height), radius)?;
        self.fill((x + 7.0, y + 6.0, width * 0.3, 3.0), 1.0, palette.accent)?;
        let words = palette.text_secondary.with_alpha(palette.text_secondary.alpha * 0.6);
        self.fill((x + 7.0, y + 14.0, width * 0.62, 3.0), 1.0, words)?;
        self.fill((x + 7.0, y + 21.0, width * 0.48, 3.0), 1.0, words)
    }

    /// The Start menu in its own style: its search field over rows of apps.
    fn start_menu(&mut self, look: &Look, area: Area) -> Result<(), RenderError> {
        let (palette, style) = (&look.panel, look.menu);
        let (x, y, width, height) = area;
        self.plate(palette, style, area, 7.0)?;
        if style == Style::Console {
            self.fill((x, y, width, 2.0), 0.0, palette.accent)?;
            self.frame((x + 5.0, y + 6.0, width - 10.0, 8.0), 0.0, palette.stroke_strong)?;
        } else {
            let alpha = if style == Style::Glass { 0.6 } else { 1.0 };
            self.fill((x + 5.0, y + 5.0, width - 10.0, 8.0), 4.0, palette.surface_control.with_alpha(alpha))?;
        }
        self.fill((x + 9.0, y + 8.0, 14.0, 3.0), 1.0, palette.text_secondary)?;
        let columns = (((width - 6.0) / 16.0).floor() as usize).max(3);
        let side = (width - columns as f32 * 16.0 + 6.0) / 2.0;
        for row in 0..3 {
            let top = y + 19.0 + row as f32 * 14.0;
            if top + 10.0 >= y + height - 2.0 {
                break;
            }
            for column in 0..columns {
                self.app(column + row, (x + side + column as f32 * 16.0, top), 10.0)?;
            }
        }
        Ok(())
    }
}
