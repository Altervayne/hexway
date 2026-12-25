//! Drawing the media panel: the chrome, the large session's art, words and
//! player chip, its timeline (or "Live"), the transport with play as the one
//! orange control, the other sessions' rows, or the empty state when nothing
//! plays. Focus rings show only after a key.

// -- Crate Imports --
use super::{HEADING, LARGE, MediaPanel, Target, rect, time_text};
use crate::config::BarStyle;
use crate::render::theme::Palette;
use crate::render::{
    Error as RenderError, Fill, LayerKey, LayerPainter, LayerScene, LogicalPoint, LogicalRect, RenderContext, Shape,
    ShapeAxis, TextAlignment, TextStyle,
};
use crate::ui::controls::{PressLook, SliderLook, centred_box, control_plate, draw_focus_ring, draw_press_plate, draw_slider};
use crate::ui::copy::{MEDIA_LIVE, MEDIA_PAUSED, MEDIA_PLAYING, NOTHING_PLAYING, OTHER_PLAYERS, console_upper};
use crate::ui::glyphs::status_glyphs::{NEXT, PAUSE, PLAY, PREVIOUS};
use crate::ui::start::icon_key;
use crate::ui::status::status_view::{MediaShown, Playback};
use crate::ui::widgets::draw_art;

/// A rect moved by `origin`.
fn shifted(rect: LogicalRect, origin: LogicalPoint) -> LogicalRect {
    LogicalRect {
        left: rect.left + origin.x,
        top: rect.top + origin.y,
        right: rect.right + origin.x,
        bottom: rect.bottom + origin.y,
    }
}

/// Draws one frame of the media panel.
pub struct MediaPainter<'a> {
    panel: &'a MediaPanel,
    palette: &'a Palette,
}

impl MediaPanel {
    /// The painter for a frame of the panel in `palette`.
    pub fn painter<'a>(&'a self, palette: &'a Palette) -> MediaPainter<'a> {
        MediaPainter { panel: self, palette: self.frame.ground_palette(palette) }
    }

    /// Whether its outline is one glass can be cut to.
    pub(in crate::ui::status) fn takes_glass(&self) -> bool {
        self.style == BarStyle::Premium
    }

    fn look(&self, target: Target, disabled: bool) -> PressLook {
        PressLook {
            hovered: self.hovered == Some(target),
            pressed: self.pressed == Some(target),
            disabled,
        }
    }

    fn ring(&self, context: &mut RenderContext<'_>, palette: &Palette, target: Target, bounds: LogicalRect) -> Result<(), RenderError> {
        if self.keyboard && self.focus == target {
            draw_focus_ring(context, palette, self.style, bounds, 6.0)?;
        }
        Ok(())
    }

    fn draw(&self, context: &mut RenderContext<'_>, palette: &Palette) -> Result<(), RenderError> {
        let panel = self.frame.panel_rect(self.panel_size());
        let origin = LogicalPoint {
            x: panel.left,
            y: panel.top,
        };
        self.frame.draw_under(context, palette, self.style, panel)?;
        match self.large() {
            Some(large) => {
                self.draw_large(context, palette, large, origin)?;
                self.draw_timeline(context, palette, large, origin)?;
                self.draw_transport(context, palette, large, origin)?;
                self.draw_others(context, palette, origin)?;
            }
            None => self.draw_empty(context, palette, origin)?,
        }
        self.frame.draw_over(context, palette, self.style, panel)
    }

    fn draw_large(&self, context: &mut RenderContext<'_>, palette: &Palette, large: &MediaShown, origin: LogicalPoint) -> Result<(), RenderError> {
        let console = self.style == BarStyle::Console;
        draw_art(context, shifted(rect(16.0, 16.0, 96.0, 96.0), origin), Some(large), palette, console)?;
        let line = |top: f32, height: f32| shifted(rect(128.0, top, 216.0, height), origin);
        context.draw_text(large.title.as_str(), TextStyle::Heading, line(16.0, 32.0), palette.text_primary, TextAlignment::Leading)?;
        context.draw_text(large.artist.as_str(), TextStyle::Body, line(50.0, 20.0), palette.text_secondary, TextAlignment::Leading)?;
        if large.app_name.is_empty() {
            return Ok(());
        }
        let chip = shifted(self.app_chip(), origin);
        let look = self.look(Target::AppChip, false);
        let fill = if look.hovered || look.pressed { palette.surface_pressed } else { palette.surface_control };
        context.fill_shape(&control_plate(self.style, chip, 6.0), Fill::Solid(fill))?;
        if let Some(icon) = &large.icon {
            let pixels = context.dpi_scale().logical_to_physical(16.0).max(1) as u32;
            let icon_box = LogicalRect { left: chip.left + 4.0, right: chip.left + 20.0, ..centred_box(chip, 16.0) };
            context.draw_image(icon_key(icon, pixels), icon_box, 1.0)?;
        }
        let name = LogicalRect { left: chip.left + 26.0, right: chip.right - 8.0, ..chip };
        context.draw_text(large.app_name.as_str(), TextStyle::Caption, name, palette.text_primary, TextAlignment::Leading)?;
        self.ring(context, palette, Target::AppChip, chip)
    }

    fn draw_timeline(&self, context: &mut RenderContext<'_>, palette: &Palette, large: &MediaShown, origin: LogicalPoint) -> Result<(), RenderError> {
        let Some(timeline) = large.timeline else {
            return Ok(());
        };
        let row = shifted(rect(16.0, 128.0, 328.0, 20.0), origin);
        let Some(duration) = timeline.duration else {
            let live = self.catalog.text(MEDIA_LIVE);
            let live = if self.style == BarStyle::Console { console_upper(live) } else { live.to_owned() };
            return context.draw_text(&live, TextStyle::Label, row, palette.text_secondary, TextAlignment::Leading);
        };
        let elapsed = self.scrub.unwrap_or_else(|| timeline.elapsed_at(self.now).as_millis() as u64);
        let total = duration.as_millis().max(1) as u64;
        let elapsed_box = LogicalRect { right: row.left + 44.0, ..row };
        context.draw_text(&time_text(elapsed / 1000), TextStyle::Caption, elapsed_box, palette.text_secondary, TextAlignment::Leading)?;
        let duration_box = LogicalRect { left: row.right - 44.0, ..row };
        context.draw_text(&time_text(total / 1000), TextStyle::Caption, duration_box, palette.text_secondary, TextAlignment::Trailing)?;
        let band = shifted(MediaPanel::timeline_band(), origin);
        let look = SliderLook {
            hovered: self.hovered == Some(Target::Timeline),
            small: true,
            read_only: self.seekable().is_none(),
            ..SliderLook::default()
        };
        draw_slider(context, palette, self.style, band, (elapsed as f32 / total as f32).min(1.0), look)?;
        self.ring(context, palette, Target::Timeline, band)
    }

    fn draw_transport(&self, context: &mut RenderContext<'_>, palette: &Palette, large: &MediaShown, origin: LogicalPoint) -> Result<(), RenderError> {
        let transport = large.transport;
        for (target, glyph, enabled) in [(Target::Previous, &PREVIOUS, transport.previous), (Target::Next, &NEXT, transport.next)] {
            let bounds = shifted(self.transport(target), origin);
            draw_press_plate(context, palette, self.style, bounds, self.look(target, !enabled))?;
            let ink = if enabled { palette.text_primary } else { palette.text_disabled };
            context.fill_glyph(glyph, centred_box(bounds, 20.0), ink)?;
            self.ring(context, palette, target, bounds)?;
        }
        let play = shifted(self.transport(Target::Play), origin);
        let look = self.look(Target::Play, false);
        let fill = if look.pressed {
            palette.accent_pressed
        } else if look.hovered {
            palette.accent_hover
        } else {
            palette.accent
        };
        let shape = match self.style {
            BarStyle::Premium => Shape::RoundedRect { bounds: play, radius: 24.0 },
            BarStyle::Console => Shape::Hexagon { bounds: play, point_depth: 12.0, axis: ShapeAxis::Horizontal },
        };
        context.fill_shape(&shape, Fill::Solid(fill))?;
        let glyph = if large.playback == Playback::Playing { &PAUSE } else { &PLAY };
        context.fill_glyph(glyph, centred_box(play, 20.0), palette.on_accent)?;
        self.ring(context, palette, Target::Play, play)
    }

    fn draw_others(&self, context: &mut RenderContext<'_>, palette: &Palette, origin: LogicalPoint) -> Result<(), RenderError> {
        let others = self.others_in_view();
        if others.is_empty() {
            return Ok(());
        }
        let heading = self.catalog.text(OTHER_PLAYERS);
        let heading = if self.style == BarStyle::Console { console_upper(heading) } else { heading.to_owned() };
        let heading_box = shifted(rect(16.0, LARGE, 328.0, HEADING), origin);
        context.draw_text(&heading, TextStyle::Label, heading_box, palette.text_secondary, TextAlignment::Leading)?;
        let pixels = context.dpi_scale().logical_to_physical(24.0).max(1) as u32;
        for (slot, session) in others {
            let row = shifted(MediaPanel::row(slot), origin);
            let target = Target::Row(session.token);
            let look = self.look(target, false);
            draw_press_plate(context, palette, self.style, LogicalRect { left: row.left + 8.0, right: row.right - 8.0, ..row }, look)?;
            let palette = self.frame.plate_palette(palette, look.lit());
            if let Some(icon) = &session.icon {
                let icon_box = LogicalRect { left: row.left + 16.0, right: row.left + 40.0, ..centred_box(row, 24.0) };
                context.draw_image(icon_key(icon, pixels), icon_box, 1.0)?;
            }
            let title = LogicalRect { left: row.left + 52.0, right: row.left + 248.0, ..row };
            context.draw_text(session.title.as_str(), TextStyle::Body, title, palette.text_primary, TextAlignment::Leading)?;
            let state = if session.playback == Playback::Playing { MEDIA_PLAYING } else { MEDIA_PAUSED };
            let state_box = LogicalRect { left: row.left + 232.0, right: row.left + 296.0, ..row };
            context.draw_text(self.catalog.text(state), TextStyle::Caption, state_box, palette.text_tertiary, TextAlignment::Trailing)?;
            self.ring(context, palette, target, row)?;
            let play = shifted(MediaPanel::row_play(slot), origin);
            let target = Target::RowPlay(session.token);
            let enabled = session.transport.toggles(session.playback);
            draw_press_plate(context, palette, self.style, play, self.look(target, !enabled))?;
            let glyph = if session.playback == Playback::Playing { &PAUSE } else { &PLAY };
            let ink = if enabled { palette.text_primary } else { palette.text_disabled };
            context.fill_glyph(glyph, centred_box(play, 16.0), ink)?;
            self.ring(context, palette, target, play)?;
        }
        Ok(())
    }

    fn draw_empty(&self, context: &mut RenderContext<'_>, palette: &Palette, origin: LogicalPoint) -> Result<(), RenderError> {
        let hexagon = Shape::Hexagon {
            bounds: shifted(rect(160.0, 47.0, 40.0, 34.0), origin),
            point_depth: 10.0,
            axis: ShapeAxis::Horizontal,
        };
        context.outline_shape(&hexagon, palette.stroke_strong)?;
        let words = shifted(rect(16.0, 96.0, 328.0, 24.0), origin);
        context.draw_text(self.catalog.text(NOTHING_PLAYING), TextStyle::Body, words, palette.text_secondary, TextAlignment::Center)
    }
}

impl LayerPainter for MediaPainter<'_> {
    fn paint_base(&mut self, context: &mut RenderContext<'_>) -> Result<(), RenderError> {
        self.panel.draw(context, self.palette)
    }

    fn scene(&mut self) -> LayerScene {
        LayerScene { layers: Vec::new() }
    }

    fn paint_layer(&mut self, _key: LayerKey, _context: &mut RenderContext<'_>) -> Result<(), RenderError> {
        Ok(())
    }
}
