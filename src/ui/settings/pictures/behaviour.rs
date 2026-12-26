//! The pictures of what a bar does: how it groups its windows, and what it
//! leaves on the edge while it hides.

// -- Crate Imports --
use super::band::Band;
use super::parts::{Look, TOP};
use super::sketch::Sketch;
use crate::config::BarForm;
use crate::render::Error as RenderError;

/// The apps shown, and how many windows each button stands for: a button per
/// app, then a button per window.
const PER_APP: [(usize, usize); 3] = [(1, 2), (3, 3), (0, 1)];
const PER_WINDOW: [(usize, usize); 6] = [(1, 1), (1, 1), (3, 1), (3, 1), (3, 1), (0, 1)];
/// A bar's thickness, that of a wide one down a side, and how far an island
/// stands off the edge.
const BAR: f32 = 26.0;
const WIDE_BAR: f32 = 64.0;
const ISLAND_REST: f32 = 4.0;
/// The room Start takes, and the gaps after it and between buttons.
const START: f32 = 22.0;
const START_GAP: f32 = 4.0;
const BUTTON_GAP: f32 = 3.0;
/// How many buttons a side of the picture has room for.
const DOWN_A_SIDE: usize = 4;
/// A dock's height, how far it stands off the edge, and its icons' most.
const DOCK: f32 = 29.0;
const DOCK_REST: f32 = 4.0;
const DOCK_ICON: f32 = 18.0;

impl Sketch<'_, '_> {
    /// A bar with a button per app or per window, with their titles where
    /// `labelled`.
    pub(super) fn grouping(&mut self, look: &Look, (per_app, labelled): (bool, bool), size: (f32, f32)) -> Result<(), RenderError> {
        let buttons: &[(usize, usize)] = if per_app { &PER_APP } else { &PER_WINDOW };
        if look.form == BarForm::Dock {
            return self.dock_grouping(look, buttons, size);
        }
        let (palette, band) = (&look.palette, Band::of(look, size));
        let length = band.length();
        let thick = if look.is_wide() { WIDE_BAR } else { BAR };
        let buttons = if band.is_side() { &buttons[..buttons.len().min(DOWN_A_SIDE)] } else { buttons };
        let count = buttons.len() as f32;
        let most = if band.is_side() { 18.0 } else if !labelled { 22.0 } else if per_app { 40.0 } else { 23.0 };
        let long = (((length - 8.0 - START) / count).floor() - BUTTON_GAP).min(most);
        let group = START + START_GAP + count * (long + BUTTON_GAP) - BUTTON_GAP;
        let mut along = if look.is_centred() { (length - group) / 2.0 } else { 4.0 };
        if along + group > length - 2.0 {
            along = 2.0;
        }
        let first = along + START + START_GAP;
        let rest = if look.form == BarForm::Islands { ISLAND_REST } else { 0.0 };
        if look.form == BarForm::Islands {
            self.start_island(look, band.area((along - 1.0, rest), (START, thick)), 9.0)?;
            self.plate(palette, look.style, band.area((first - 2.0, rest), (group - START, thick)), 9.0)?;
        } else {
            self.plate(palette, look.style, band.whole(thick), 0.0)?;
        }
        self.start_mark(look, band.at(along + START / 2.0, rest + thick / 2.0), 11.0)?;
        let radius = if look.is_console() { 0.0 } else { 4.0 };
        for (index, &(app, windows)) in buttons.iter().enumerate() {
            let along = first + index as f32 * (long + BUTTON_GAP);
            let front = index == 0;
            let ground = if front { palette.surface_pressed } else { palette.surface_control };
            let (x, y, wide, high) = band.area((along, rest + 2.0), (long, thick - 4.0));
            self.fill((x, y, wide, high), radius, ground)?;
            if band.is_side() {
                let side = (long - 2.0).min(14.0);
                // Clear of the marks beside it.
                let (slim, ..) = band.area((along, rest + (thick - side) / 2.0 + 2.0), (long, side));
                let x = if labelled { x + 7.0 } else { slim };
                self.app(app, (x, y + (high - side) / 2.0), side)?;
                if labelled {
                    self.fill((x + side + 4.0, y + high / 2.0 - 1.0, wide - side - 16.0, 2.5), 1.0, palette.text_primary)?;
                }
            } else {
                let side = (long - 2.0).min(14.0);
                let aside = labelled && long > 20.0;
                self.app(app, (x + if aside { 3.0 } else { (long - side) / 2.0 }, y + 3.0), side)?;
                if aside && long > 30.0 {
                    self.fill((x + 20.0, y + 9.0, long - 24.0, 2.5), 1.0, palette.text_primary)?;
                }
            }
            self.window_marks(look, band, (windows, front), (along + long / 2.0, rest + 3.5))?;
        }
        if along + group < length - 34.0 {
            let (x, y) = band.at(length - 5.0, rest + thick / 2.0);
            if look.form == BarForm::Islands {
                self.plate(palette, look.style, band.area((length - 35.0, rest), (34.0, thick)), 9.0)?;
            }
            self.status(palette, x, y)?;
        }
        Ok(())
    }

    /// The marks at the foot of a button about `along`: a long line for the
    /// app in front, else one mark per window.
    fn window_marks(&mut self, look: &Look, band: Band, (windows, front): (usize, bool), (along, up): (f32, f32)) -> Result<(), RenderError> {
        if front {
            let long = if band.is_side() { 8.0 } else { 14.0 };
            return self.fill(band.area((along - long / 2.0, up), (long, 2.5)), 1.0, look.palette.active_line);
        }
        let length = if windows > 1 { 3.0 } else { 5.0 };
        let count = windows.min(3);
        let first = along - (count as f32 * (length + 2.0) - 2.0) / 2.0;
        for index in 0..count {
            self.fill(band.area((first + index as f32 * (length + 2.0), up), (length, 2.5)), 1.0, look.palette.text_tertiary)?;
        }
        Ok(())
    }

    /// A dock with an icon per app or per window: it never has their titles.
    fn dock_grouping(&mut self, look: &Look, buttons: &[(usize, usize)], (width, height): (f32, f32)) -> Result<(), RenderError> {
        self.top_bar(look, width)?;
        let tiles = (buttons.len() + usize::from(!look.placed.cornered)) as f32;
        let side = (((width - 20.0) / tiles).floor() - BUTTON_GAP).min(DOCK_ICON);
        let wide = 10.0 + tiles * (side + BUTTON_GAP) - BUTTON_GAP;
        let (left, top) = ((width - wide) / 2.0, height - DOCK - DOCK_REST);
        self.plate(&look.palette, look.style, (left, top, wide, DOCK), 8.0)?;
        let (mut x, y) = (left + 5.0, top + 4.0 + (DOCK_ICON - side) / 2.0);
        if !look.placed.cornered {
            self.start_tile(look, (x, y), side)?;
            x += side + BUTTON_GAP;
        }
        for (index, &(app, windows)) in buttons.iter().enumerate() {
            self.app(app, (x, y), side)?;
            self.dock_marks(look, (windows, index == 0), (x, top + DOCK - 5.0, side))?;
            x += side + BUTTON_GAP;
        }
        Ok(())
    }

    /// A window over the whole screen, and the `line` a hidden bar leaves: a
    /// short one in the accent for a dock, else a hairline along the edge with
    /// a mark where Start is.
    pub(super) fn hidden(&mut self, look: &Look, line: bool, (width, height): (f32, f32)) -> Result<(), RenderError> {
        let (palette, band) = (&look.palette, Band::of(look, (width, height)));
        let top = if look.form == BarForm::Dock { TOP + 4.0 } else { 8.0 };
        self.app_window(look, (width * 0.14, top, width * 0.72, height - top - 18.0))?;
        if look.form == BarForm::Dock {
            // The top bar never hides.
            self.top_bar(look, width)?;
        }
        if !line {
            return Ok(());
        }
        if look.form == BarForm::Dock {
            let long = width * 0.46;
            for (inset, strength) in [(0.0, 0.25), (0.1, 0.6), (0.2, 1.0)] {
                let inset = long * inset;
                let part = ((width - long) / 2.0 + inset, height - 4.0, long - 2.0 * inset, 3.0);
                self.fill(part, 0.0, palette.accent.with_alpha(strength))?;
            }
            return Ok(());
        }
        let (long, centred) = (band.length(), look.is_centred());
        let spans: &[(f32, f32)] = match (look.form, centred) {
            (BarForm::Islands, true) => &[(long * 0.28, long * 0.4), (long * 0.43, long * 0.7), (long - 44.0, long - 4.0)],
            (BarForm::Islands, false) if band.is_side() => &[(4.0, 28.0), (34.0, long * 0.7), (long - 20.0, long - 4.0)],
            (BarForm::Islands, false) => &[(4.0, 30.0), (36.0, long * 0.56), (long - 44.0, long - 4.0)],
            _ => &[(0.0, long)],
        };
        for (from, to) in spans {
            self.fill(band.area((*from, 0.0), (to - from, 3.0)), 0.0, palette.surface_base)?;
            self.fill(band.area((*from, 0.0), (to - from, 2.0)), 0.0, palette.text_secondary.with_alpha(0.75))?;
        }
        let start = if centred { long * 0.34 } else { 16.0 };
        self.fill(band.area((start - 8.0, 0.0), (16.0, 3.0)), 0.0, palette.accent)
    }
}
