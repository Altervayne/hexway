//! A preset close up: the Start corner of its bar with a menu beside it, the
//! menu's first line selected.

// -- Crate Imports --
use super::band::Band;
use super::parts::{Look, ON_ISLAND, Style, TOP};
use super::sketch::{Area, Sketch};
use crate::config::{BarForm, DockEdge};
use crate::render::Error as RenderError;

/// How much of a bar's own thickness the picture shows it at.
const CLOSENESS: f32 = 0.62;
/// A bar down a side, slim and wide, at that closeness; a wide one is cut to
/// leave its menu room.
const SLIM: f32 = 35.0;
const WIDE: f32 = 56.0;
/// The dock, how far it stands off the edge, and its apps' side.
const DOCK_HEIGHT: f32 = 30.0;
const DOCK_REST: f32 = 4.0;
const DOCK_APP: f32 = 18.0;
const DOCK_GAP: f32 = 5.0;
/// The windows each app on a dock has open, the first one in front.
const DOCK_WINDOWS: [usize; 4] = [1, 2, 0, 1];
/// The most apps the picture is wide enough for.
const MOST_APPS: usize = 6;
const APP_GAP: f32 = 6.0;

/// The corner's bar.
struct Bar {
    /// How far it stands off its edge.
    rest: f32,
    thick: f32,
    /// The Start button's height, and an app's side.
    size: f32,
    /// The room Start takes.
    start: f32,
}

impl Bar {
    fn of(look: &Look) -> Bar {
        let thick = match look.edge().is_horizontal() {
            true => (look.thickness * CLOSENESS).round(),
            false if look.is_wide() => WIDE,
            false => SLIM,
        };
        let rest = if look.form == BarForm::Islands { 4.0 } else { 0.0 };
        let size = (thick.min(SLIM) * 0.56).round();
        let start = if look.edge().is_horizontal() { (size * 1.5 + 8.0).max(thick) } else { SLIM };
        Bar { rest, thick, size, start }
    }

    /// Its middle, up from the edge.
    fn middle(&self) -> f32 {
        self.rest + self.thick / 2.0
    }
}

impl Sketch<'_, '_> {
    pub(super) fn corner(&mut self, look: &Look, (width, height): (f32, f32)) -> Result<(), RenderError> {
        let left = if look.form == BarForm::Islands { 4.0 } else { 5.0 };
        let most = (width - 16.0).min(112.0);
        if look.form == BarForm::Dock {
            let foot = DOCK_REST + DOCK_HEIGHT + if look.placed.cornered { 5.0 } else { 4.0 };
            self.menu(look, (left, TOP + 3.0, most, height - foot - TOP - 3.0))?;
            return self.corner_dock(look, (width, height));
        }
        let (bar, band) = (Bar::of(look), Band::of(look, (width, height)));
        let (x, y, room, high) = band.beside(bar.rest + bar.thick, (6.0, 4.0));
        let wide = room.min(most);
        let x = match look.edge() {
            DockEdge::Left => x,
            DockEdge::Right => x + room - wide,
            DockEdge::Top | DockEdge::Bottom => left,
        };
        self.menu(look, (x, y, wide, high))?;
        self.corner_bar(look, &bar, band)
    }

    /// The menu, in Start's style: a heading, the selected line in the
    /// accent's wash, and two more.
    fn menu(&mut self, look: &Look, area: Area) -> Result<(), RenderError> {
        let (palette, square) = (&look.panel, look.menu == Style::Console);
        let (x, y, width, height) = area;
        let round = |radius: f32| if square { 0.0 } else { radius };
        self.plate(palette, look.menu, area, round(8.0))?;
        if square {
            self.fill((x, y, width, 2.0), 0.0, palette.accent)?;
            self.fill((x, y, 2.0, 9.0), 0.0, palette.accent)?;
        }
        self.fill((x + 8.0, y + 7.0, width * 0.3, 3.0), 1.0, palette.text_secondary)?;
        let line = ((height - 14.0) / 3.0).floor().max(10.0);
        for (index, words) in [0.5, 0.62, 0.4].into_iter().enumerate() {
            let top = y + 13.0 + index as f32 * line;
            if top + 8.0 > y + height - 1.0 {
                break;
            }
            let selected = index == 0;
            if selected {
                self.fill((x + 4.0, top, width - 8.0, line - 2.0), round(5.0), palette.accent.with_alpha(0.22))?;
                self.fill((x + 4.0, top + 2.0, 2.5, line - 6.0), round(1.0), palette.accent)?;
            }
            let middle = top + (line - 2.0) / 2.0;
            let ink = if selected { palette.accent } else { palette.text_secondary };
            self.fill((x + 11.0, middle - 3.0, 6.0, 6.0), round(2.0), ink)?;
            self.fill((x + 22.0, middle - 1.5, (width * words).min(width - 28.0), 3.0), 1.0, palette.text_primary)?;
        }
        Ok(())
    }

    fn corner_dock(&mut self, look: &Look, (width, height): (f32, f32)) -> Result<(), RenderError> {
        self.top_bar(look, width)?;
        let top = height - DOCK_REST - DOCK_HEIGHT;
        let tiles = DOCK_WINDOWS.len() + usize::from(!look.placed.cornered);
        let wide = 10.0 + tiles as f32 * (DOCK_APP + DOCK_GAP) - DOCK_GAP;
        self.plate(&look.palette, look.style, (4.0, top, wide, DOCK_HEIGHT), 8.0)?;
        let mut x = 9.0;
        if !look.placed.cornered {
            self.start_tile(look, (x, top + 4.0), DOCK_APP)?;
            x += DOCK_APP + DOCK_GAP;
        }
        for (index, windows) in DOCK_WINDOWS.into_iter().enumerate() {
            self.app(index + 1, (x, top + 4.0), DOCK_APP)?;
            self.dock_marks(look, (windows, index == 0), (x, top + DOCK_APP + 6.5, DOCK_APP))?;
            x += DOCK_APP + DOCK_GAP;
        }
        Ok(())
    }

    fn corner_bar(&mut self, look: &Look, bar: &Bar, band: Band) -> Result<(), RenderError> {
        let palette = &look.palette;
        let (thick, length) = (bar.thick, band.length());
        let radius = thick.min(SLIM) * 0.4;
        let (start, first) = if look.form == BarForm::Islands {
            let apps = 4.0 + bar.start + 6.0;
            self.start_island(look, band.area((4.0, bar.rest), (bar.start, thick)), radius)?;
            self.plate(palette, look.style, band.area((apps, bar.rest), (length, thick)), radius)?;
            (4.0, apps + 6.0)
        } else {
            self.strip(look, band, thick)?;
            (2.0, 2.0 + bar.start + 5.0)
        };
        let logo = match look.form {
            BarForm::Islands => bar.size * ON_ISLAND,
            _ if band.is_side() => bar.size * 0.9,
            _ => bar.size,
        };
        self.start_mark(look, band.at(start + bar.start / 2.0, bar.middle()), logo)?;
        for index in 0..MOST_APPS {
            let along = first + index as f32 * (bar.size + APP_GAP);
            if along + bar.size >= length - 2.0 {
                break;
            }
            let (mut x, y, ..) = band.area((along, bar.middle() - bar.size / 2.0 + 1.5), (bar.size, bar.size));
            if look.is_wide() {
                x = band.area((along, bar.rest), (bar.size, thick)).0 + 7.0;
                self.fill((x + bar.size + 4.0, y + bar.size / 2.0 - 1.5, thick - bar.size - 17.0, 3.0), 1.0, palette.text_primary)?;
            }
            if look.is_console() {
                self.frame((x - 2.5, y - 2.5, bar.size + 5.0, bar.size + 5.0), 0.0, palette.stroke_strong)?;
            }
            self.app(index + 1, (x, y), bar.size)?;
            let up = if look.is_wide() { bar.rest + 2.0 } else { bar.middle() - bar.size / 2.0 - 3.0 };
            match index {
                0 => self.running_mark(look, true, band.area((along, up), (bar.size, 2.5)))?,
                1 => self.running_mark(look, false, band.area((along + bar.size * 0.25, up), (bar.size * 0.5, 2.5)))?,
                _ => {}
            }
        }
        Ok(())
    }
}
