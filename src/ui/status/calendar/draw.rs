//! Drawing the calendar panel: the chrome, the header's date and time with a
//! line per world clock, the month's title and arrows, then the grid or the
//! year (`grid_draw`) and the agenda (`agenda_draw`). A book being read shows
//! the shared loading cue, so the painter carries the window's spinners.

// -- Crate Imports --
use super::geometry::{Geometry, ICON_BUTTON};
use super::words::{WORLD_TOMORROW, WORLD_YESTERDAY, time_text};
use super::{CalendarPanel, Target};
use crate::config::BarStyle;
use crate::render::theme::Palette;
use crate::render::{
    Color, Error as RenderError, Fill, GlyphFinish, LayerKey, LayerPainter, LayerScene,
    LogicalPoint, LogicalRect, LogicalSize, RenderContext, Shape, TextAlignment, TextStyle,
};
use crate::ui::controls::draw_focus_ring;
use crate::ui::glyphs::glyph_tools::{CHEVRON_DOWN, CHEVRON_UP};
use crate::ui::glyphs::LoadingBoxes;

/// The least room between the header's date and its time.
pub(super) const HEADER_GAP: f32 = 12.0;

/// A rect moved by `origin`.
pub(super) fn shifted(rect: LogicalRect, origin: LogicalPoint) -> LogicalRect {
    LogicalRect {
        left: rect.left + origin.x,
        top: rect.top + origin.y,
        right: rect.right + origin.x,
        bottom: rect.bottom + origin.y,
    }
}

/// Draws one frame of the calendar panel.
pub struct CalendarPainter<'a> {
    panel: &'a CalendarPanel,
    palette: &'a Palette,
    loading: LoadingBoxes,
}

impl CalendarPanel {
    /// The painter for a frame of the panel in `palette`.
    pub fn painter<'a>(&'a self, palette: &'a Palette) -> CalendarPainter<'a> {
        CalendarPainter {
            panel: self,
            palette,
            loading: LoadingBoxes::default(),
        }
    }

    pub(super) fn finish(&self) -> GlyphFinish {
        match self.style {
            BarStyle::Premium => GlyphFinish::Round,
            BarStyle::Console => GlyphFinish::Square,
        }
    }

    /// A small plate's shape: rounded, or chamfered on console.
    pub(super) fn plate(&self, bounds: LogicalRect, radius: f32) -> Shape {
        match self.style {
            BarStyle::Premium => Shape::RoundedRect { bounds, radius },
            BarStyle::Console => Shape::Chamfer { bounds, cut: 2.0 },
        }
    }

    /// The hover or press plate under `target` at `bounds`, if either.
    pub(super) fn draw_target_plate(
        &self,
        context: &mut RenderContext<'_>,
        palette: &Palette,
        target: Target,
        bounds: LogicalRect,
    ) -> Result<(), RenderError> {
        let colour = if self.pressed == Some(target) {
            palette.surface_pressed
        } else if self.hovered == Some(target) {
            palette.surface_control
        } else {
            return Ok(());
        };
        context.fill_shape(&self.plate(bounds, 6.0), Fill::Solid(colour))
    }

    /// The focus ring around `bounds` when keys moved the focus to `target`.
    pub(super) fn draw_focus(
        &self,
        context: &mut RenderContext<'_>,
        palette: &Palette,
        target: Target,
        bounds: LogicalRect,
    ) -> Result<(), RenderError> {
        if self.keyboard && self.focus == target {
            draw_focus_ring(context, palette, self.style, bounds, 6.0)?;
        }
        Ok(())
    }

    fn draw(&self, context: &mut RenderContext<'_>, palette: &Palette) -> Result<(), RenderError> {
        let geometry = self.geometry();
        let size = LogicalSize {
            width: geometry.width,
            height: geometry.height,
        };
        let panel = self.frame.panel_rect(size);
        let origin = LogicalPoint {
            x: panel.left,
            y: panel.top,
        };
        self.frame.draw_under(context, palette, self.style, panel)?;
        self.draw_header(context, palette, &geometry, origin)?;
        self.draw_nav(context, palette, &geometry, origin)?;
        self.draw_grid(context, palette, &geometry, origin)?;
        self.draw_agenda(context, palette, &geometry, origin)?;
        self.frame.draw_over(context, palette, self.style, panel)
    }

    fn draw_header(
        &self,
        context: &mut RenderContext<'_>,
        palette: &Palette,
        geometry: &Geometry,
        origin: LogicalPoint,
    ) -> Result<(), RenderError> {
        let line = shifted(geometry.header_line(), origin);
        let now = self.feed.now;
        let date_colour = if self.hovered == Some(Target::Today) {
            palette.accent
        } else {
            palette.text_primary
        };
        let mut time = time_text(now.second / 3600, now.second / 60 % 60);
        if self.feed.seconds {
            time = format!("{time}:{:02}", now.second % 60);
        }
        context.draw_text(&time, TextStyle::Answer, line, palette.text_primary, TextAlignment::Trailing)?;
        // A date too long for the room left trims before the time.
        let time_width = context.measure_text(&time, TextStyle::Answer).width.ceil();
        let date_room = LogicalRect {
            right: line.right - time_width - HEADER_GAP,
            ..line
        };
        context.draw_text(&self.header, TextStyle::BodyStrong, date_room, date_colour, TextAlignment::Leading)?;
        let focus = LogicalRect {
            right: line.left + self.date_width,
            top: line.top + 8.0,
            bottom: line.bottom - 8.0,
            ..line
        };
        self.draw_focus(context, palette, Target::Today, focus)?;
        for (index, world) in self.feed.world.iter().enumerate() {
            let line = shifted(geometry.world_line(index), origin);
            let wall = world.time.wall;
            let time = time_text(wall.hour(), wall.minute());
            let place = match world.time.days_from_local {
                0 => world.name.clone(),
                days if days > 0 => self.catalog.fill(WORLD_TOMORROW, [&world.name]),
                _ => self.catalog.fill(WORLD_YESTERDAY, [&world.name]),
            };
            let offset = crate::ui::copy::offset_hours(world.from_local, self.catalog);
            let parts: [(&str, Color); 3] = [
                (&time, palette.text_secondary),
                (&place, palette.text_secondary),
                (&offset, palette.text_tertiary),
            ];
            let mut left = line.left;
            for (text, colour) in parts {
                let width = context.measure_text(text, TextStyle::Caption).width;
                let room = LogicalRect { left, ..line };
                context.draw_text(text, TextStyle::Caption, room, colour, TextAlignment::Leading)?;
                left += width.ceil() + 6.0;
            }
        }
        Ok(())
    }

    fn draw_nav(
        &self,
        context: &mut RenderContext<'_>,
        palette: &Palette,
        geometry: &Geometry,
        origin: LogicalPoint,
    ) -> Result<(), RenderError> {
        let button = shifted(geometry.title_button(self.title_width), origin);
        self.draw_target_plate(context, palette, Target::Title, button)?;
        let text = LogicalRect {
            left: button.left + 8.0,
            ..button
        };
        context.draw_text(&self.title(), TextStyle::BodyStrong, text, palette.text_primary, TextAlignment::Leading)?;
        self.draw_focus(context, palette, Target::Title, button)?;
        for (down, target) in [(false, Target::Previous), (true, Target::Next)] {
            let arrow = shifted(geometry.arrow(down), origin);
            self.draw_target_plate(context, palette, target, arrow)?;
            let inset = (ICON_BUTTON - 16.0) / 2.0;
            let glyph_box = LogicalRect {
                left: arrow.left + inset,
                top: arrow.top + inset,
                right: arrow.right - inset,
                bottom: arrow.bottom - inset,
            };
            let glyph = if down { &CHEVRON_DOWN } else { &CHEVRON_UP };
            context.stroke_glyph(glyph, glyph_box, palette.text_secondary, self.finish())?;
            self.draw_focus(context, palette, target, arrow)?;
        }
        Ok(())
    }
}

impl LayerPainter for CalendarPainter<'_> {
    fn paint_base(&mut self, context: &mut RenderContext<'_>) -> Result<(), RenderError> {
        self.panel.draw(context, self.palette)?;
        self.loading.take_from(None, context);
        Ok(())
    }

    fn scene(&mut self) -> LayerScene {
        let mut layers = Vec::new();
        self.loading.place(&mut layers, &|_, _| true);
        LayerScene { layers }
    }

    fn paint_layer(&mut self, key: LayerKey, context: &mut RenderContext<'_>) -> Result<(), RenderError> {
        let ink = self.palette.text_secondary;
        self.loading
            .paint(key, context, ink, self.panel.finish())
            .map(|_| ())
    }
}
