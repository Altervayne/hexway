//! The parts Settings' pictures of a desktop share: the look they are drawn
//! in, a surface in its style, the Start button, the marks under running
//! apps, the status icons and the dock form's top bar.

// -- Crate Imports --
use super::band::Band;
use super::sketch::{Area, Sketch};
use crate::config::{BarForm, BarStyle, BarWidth, Detail, DockEdge, EffectiveLook};
use crate::render::theme::Palette;
use crate::render::{Color, Error as RenderError};

const WHITE: Color = Color::from_rgb8(0xFF, 0xFF, 0xFF);
/// The dock form's top bar.
pub(in crate::ui::settings) const TOP: f32 = 13.0;
/// The logo's size on an island of its own, of what it is on a bar.
pub(super) const ON_ISLAND: f32 = 0.8;

/// What a surface is made of.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(in crate::ui::settings) enum Style {
    Premium,
    Console,
    Glass,
}

impl From<BarStyle> for Style {
    fn from(style: BarStyle) -> Style {
        match style {
            BarStyle::Premium => Style::Premium,
            BarStyle::Console => Style::Console,
        }
    }
}

/// What a picture shows beside a look's own values.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(in crate::ui::settings) struct Placed {
    /// Start and the windows stand in the middle of a top or bottom bar.
    pub(super) centred: bool,
    /// In dock form, Start sits in the top bar's corner.
    pub(super) cornered: bool,
    /// The edge a bar stands on, and how wide one down a side is.
    pub(super) edge: DockEdge,
    pub(super) width: BarWidth,
    /// Glass shows as solid colour now.
    pub(super) solid: bool,
}

/// What a picture shows of a look.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(in crate::ui::settings) struct Look {
    /// What the bars are drawn in, and what the menus and windows are.
    pub(super) palette: Palette,
    pub(super) panel: Palette,
    /// Start's logo.
    pub(super) logo: Color,
    pub(super) form: BarForm,
    /// The bars' style, and the menus', which is Start's.
    pub(super) style: Style,
    pub(super) menu: Style,
    pub(super) thickness: f32,
    /// The Start island is a hexagon.
    pub(super) hexagon: bool,
    /// The marks on a bar have angled ends.
    pub(super) angled: bool,
    pub(super) placed: Placed,
}

impl Look {
    /// `look` with its bars drawn in `palette` and the rest in `panel`, the
    /// bars and Start as `placed` says. On glass, solid too, the logo has an
    /// ink of its own.
    pub(in crate::ui::settings) fn of(look: &EffectiveLook, (palette, panel): (Palette, Palette), placed: Placed) -> Look {
        let glass = look.glass.is_on() && !placed.solid;
        let style = |own: BarStyle| if glass { Style::Glass } else { own.into() };
        let console = look.bar_style == BarStyle::Console;
        Look {
            palette,
            panel,
            logo: if look.glass.is_on() { palette.logo.brackets } else { palette.accent },
            form: look.form,
            style: style(look.bar_style),
            menu: style(look.start_style),
            thickness: look.thickness_logical_pixels,
            hexagon: console || look.details.contains(Detail::HexagonIsland),
            angled: console || look.details.contains(Detail::HexBars),
            placed,
        }
    }

    pub(in crate::ui::settings) fn palette(&self) -> &Palette {
        &self.palette
    }

    /// What its menus and windows are drawn in.
    pub(in crate::ui::settings) fn panel(&self) -> &Palette {
        &self.panel
    }

    pub(in crate::ui::settings) fn style(&self) -> Style {
        self.style
    }

    /// Whether Start stands in the top bar's corner rather than on the dock.
    pub(in crate::ui::settings) fn is_cornered(&self) -> bool {
        self.placed.cornered
    }

    pub(super) fn is_console(&self) -> bool {
        self.style == Style::Console
    }

    /// The edge its bar stands on; a dock only ever stands on the bottom one.
    pub(super) fn edge(&self) -> DockEdge {
        if self.form == BarForm::Dock { DockEdge::Bottom } else { self.placed.edge }
    }

    /// Whether its bar runs down a side, wide enough for the windows' names.
    pub(super) fn is_wide(&self) -> bool {
        !self.edge().is_horizontal() && self.placed.width == BarWidth::Wide
    }

    /// Whether Start and the windows stand in its bar's middle; down a side
    /// they never do.
    pub(super) fn is_centred(&self) -> bool {
        self.placed.centred && self.edge().is_horizontal()
    }
}

impl Sketch<'_, '_> {
    /// A surface: a rounded plate, a framed square one, or see-through glass
    /// with a lit top edge.
    pub(in crate::ui::settings) fn plate(&mut self, palette: &Palette, style: Style, area: Area, radius: f32) -> Result<(), RenderError> {
        match style {
            Style::Premium => {
                self.fill(area, radius, palette.surface_raised)?;
                self.frame(area, radius, palette.stroke_subtle)
            }
            Style::Console => {
                self.fill(area, 0.0, palette.surface_base)?;
                self.frame(area, 0.0, palette.stroke_strong)
            }
            Style::Glass => {
                let (x, y, width, _) = area;
                self.fill(area, radius + 1.0, palette.surface_raised.with_alpha(0.42))?;
                self.frame(area, radius + 1.0, WHITE.with_alpha(0.6))?;
                self.fill((x + radius, y + 1.0, width - 2.0 * radius, 1.0), 0.0, WHITE.with_alpha(0.6))
            }
        }
    }

    /// Start's logo about `center`: a stretched hexagon.
    pub(super) fn start_mark(&mut self, look: &Look, (x, y): (f32, f32), size: f32) -> Result<(), RenderError> {
        let (half, reach, flat) = (size / 2.0, size * 0.75, size * 0.375);
        let points = [(x - reach, y), (x - flat, y - half), (x + flat, y - half), (x + reach, y), (x + flat, y + half), (x - flat, y + half)];
        self.polygon(&points, look.logo)
    }

    /// Start's own island: a hexagon, its points along the bar, or a plate as
    /// the others are.
    pub(super) fn start_island(&mut self, look: &Look, area: Area, radius: f32) -> Result<(), RenderError> {
        if !look.hexagon {
            return self.plate(&look.palette, look.style, area, radius);
        }
        let (palette, (x, y, width, height)) = (&look.palette, area);
        let (right, foot, middle, centre) = (x + width, y + height, y + height / 2.0, x + width / 2.0);
        let point = width.min(height) * 0.28;
        let across = [(x, middle), (x + point, y), (right - point, y), (right, middle), (right - point, foot), (x + point, foot)];
        let down = [(centre, y), (right, y + point), (right, foot - point), (centre, foot), (x, foot - point), (x, y + point)];
        let points = if look.edge().is_horizontal() { across } else { down };
        let (ground, line) = match look.style {
            Style::Premium => (palette.surface_raised, palette.stroke_subtle),
            Style::Console => (palette.surface_base, palette.stroke_strong),
            Style::Glass => (palette.surface_raised.with_alpha(0.42), WHITE.with_alpha(0.6)),
        };
        self.polygon(&points, ground)?;
        self.polygon_edge(&points, line)
    }

    /// Start on a dock: the logo on a tile as large as an app, `side` wide.
    pub(in crate::ui::settings) fn start_tile(&mut self, look: &Look, (x, y): (f32, f32), side: f32) -> Result<(), RenderError> {
        let palette = &look.palette;
        let (radius, line) = if look.is_console() { (0.0, palette.stroke_strong) } else { (side * 0.25, palette.stroke_subtle) };
        self.fill((x, y, side, side), radius, palette.surface_control)?;
        self.frame((x, y, side, side), radius, line)?;
        self.start_mark(look, (x + side / 2.0, y + side / 2.0), side * 0.5)
    }

    /// The marks of `windows` windows under a dock's app `side` wide at `x`:
    /// a line for the app in front, else a dot for each, square on console.
    pub(super) fn dock_marks(&mut self, look: &Look, (windows, front): (usize, bool), (x, y, side): (f32, f32, f32)) -> Result<(), RenderError> {
        let radius = if look.is_console() { 0.0 } else { 0.6 };
        let middle = x + side / 2.0;
        if front {
            return self.fill((middle - side * 0.22, y, side * 0.44, 2.0), radius, look.palette.active_line);
        }
        let count = windows.min(3);
        let first = middle - (count as f32 * 3.5 - 1.5) / 2.0;
        for index in 0..count {
            self.fill((first + index as f32 * 3.5, y, 2.0, 2.0), radius, look.palette.text_primary)?;
        }
        Ok(())
    }

    /// The mark of a running app on a bar, along its edge, brighter for the
    /// one in `front`: angled ends, or a pill, square on console.
    pub(super) fn running_mark(&mut self, look: &Look, front: bool, (x, y, width, height): Area) -> Result<(), RenderError> {
        let ink = if front { look.palette.active_line } else { look.palette.text_tertiary };
        if look.angled && width >= height {
            let points = [(x, y + height), (x + height, y), (x + width - height, y), (x + width, y + height)];
            return self.polygon(&points, ink);
        }
        if look.angled {
            let points = [(x, y), (x + width, y + width), (x + width, y + height - width), (x, y + height)];
            return self.polygon(&points, ink);
        }
        let radius = if look.is_console() { 0.0 } else { width.min(height) / 2.0 };
        self.fill((x, y, width, height), radius, ink)
    }

    /// The clock and an icon, ending at `right`; nothing where there is no
    /// room for them.
    pub(super) fn status(&mut self, palette: &Palette, right: f32, middle: f32) -> Result<(), RenderError> {
        if right < 80.0 {
            return Ok(());
        }
        self.fill((right - 17.0, middle - 4.0, 17.0, 2.5), 1.0, palette.text_primary)?;
        self.fill((right - 14.0, middle + 1.5, 14.0, 2.5), 1.0, palette.text_secondary)?;
        self.fill((right - 26.0, middle - 2.5, 5.0, 5.0), 1.0, palette.text_secondary)
    }

    /// The clock at the end of `band`, whose middle is `up` from the edge.
    pub(super) fn end_of(&mut self, palette: &Palette, band: Band, up: f32) -> Result<(), RenderError> {
        if !band.is_side() {
            let (right, middle) = band.at(band.length() - 6.0, up);
            return self.status(palette, right, middle);
        }
        let (x, y) = band.at(band.length() - 9.0, up);
        self.fill((x - 5.5, y - 3.0, 11.0, 2.5), 1.0, palette.text_primary)?;
        self.fill((x - 4.0, y + 1.5, 8.0, 2.5), 1.0, palette.text_secondary)
    }

    /// The dock form's top bar, `width` wide. With Start in its corner, Start
    /// stands at its left end and the app's name follows.
    pub(in crate::ui::settings) fn top_bar(&mut self, look: &Look, width: f32) -> Result<(), RenderError> {
        self.plate(&look.palette, look.style, (-2.0, -2.0, width + 4.0, TOP + 2.0), 0.0)?;
        let middle = TOP / 2.0;
        let mut name = 5.0;
        if look.placed.cornered {
            self.start_mark(look, (10.0, middle), 9.0)?;
            name = 21.0;
        }
        self.fill((name, middle - 1.5, 15.0, 2.5), 1.0, look.palette.text_primary)?;
        self.status(&look.palette, width - 5.0, middle)
    }

    /// A docked bar `thick` along its whole edge.
    pub(super) fn strip(&mut self, look: &Look, band: Band, thick: f32) -> Result<(), RenderError> {
        let palette = &look.palette;
        if look.style == Style::Glass {
            return self.plate(palette, Style::Glass, band.whole(thick), 0.0);
        }
        self.fill(band.area((0.0, 0.0), (band.length(), thick)), 0.0, palette.surface_base)?;
        let line = if look.is_console() { palette.stroke_strong } else { palette.stroke_subtle };
        self.fill(band.area((0.0, thick - 1.0), (band.length(), 1.0)), 0.0, line)
    }
}
