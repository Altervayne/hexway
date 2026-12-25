//! Drawing the quick settings panel: the chrome, the media row (art, title,
//! artist, play or pause), the volume row (the mute button carrying the
//! volume's glyph, the slider, the number, the mixer's chevron), the mixer's
//! rows clipped to their viewport, the output row, and the footer on the
//! panel's base colour with the gear; the radios, the network, the power
//! and the rows to Windows' pages draw from their own files. Focus rings show
//! only after a key.

// -- Crate Imports --
use super::draw_links::shifted;
use super::geometry::Geometry;
use super::{QuickSettingsPanel, Target};
use crate::config::{BarStyle, DockEdge};
use crate::render::theme::Palette;
use crate::render::{
    Error as RenderError, Fill, GlyphFinish, LayerKey, LayerPainter, LayerScene, LogicalPoint, LogicalRect,
    RenderContext, Shape, TextAlignment, TextStyle,
};
use crate::ui::controls::{
    PressLook, SliderLook, centred_box, draw_focus_ring, draw_icon_button, draw_link_row, draw_press_plate,
    draw_slider,
};
use crate::ui::copy::{OPENS_SOUND, OUTPUT_UNNAMED, RUNS_AS_ADMINISTRATOR, SYSTEM_SOUNDS, VOLUME_NO_OUTPUT};
use crate::ui::glyphs::glyph_set::{HEXWAY_SETTINGS, HEXWAY_SETTINGS_CONSOLE};
use crate::ui::glyphs::glyph_tools::{CHEVRON_DOWN, CHEVRON_UP};
use crate::ui::glyphs::status_glyphs::{HEADSET, MUTE_CROSS, PAUSE, PLAY, SPEAKER, draw_volume};
use crate::ui::start::{corner_strip, icon_key, panel_shape};
use crate::ui::status::status_view::{MixerFeed, MixerLine, OutputKind, Playback, VolumeShown};
use crate::ui::widgets::draw_art;

/// Draws one frame of the quick settings panel.
pub struct QuickSettingsPainter<'a> {
    panel: &'a QuickSettingsPanel,
    palette: &'a Palette,
}

impl QuickSettingsPanel {
    /// The painter for a frame of the panel in `palette`.
    pub fn painter<'a>(&'a self, palette: &'a Palette) -> QuickSettingsPainter<'a> {
        QuickSettingsPainter { panel: self, palette: self.frame.ground_palette(palette) }
    }

    /// Whether its outline is one glass can be cut to.
    pub(in crate::ui::status) fn takes_glass(&self) -> bool {
        self.style == BarStyle::Premium
    }

    pub(super) fn finish(&self) -> GlyphFinish {
        match self.style {
            BarStyle::Premium => GlyphFinish::Round,
            BarStyle::Console => GlyphFinish::Square,
        }
    }

    pub(super) fn look(&self, target: Target, disabled: bool) -> PressLook {
        PressLook {
            hovered: self.hovered == Some(target),
            pressed: self.pressed == Some(target),
            disabled,
        }
    }

    pub(super) fn focus_ring(&self, context: &mut RenderContext<'_>, palette: &Palette, target: Target, bounds: LogicalRect) -> Result<(), RenderError> {
        if self.keyboard && self.focus == target {
            draw_focus_ring(context, palette, self.style, bounds, 6.0)?;
        }
        Ok(())
    }

    fn draw(&self, context: &mut RenderContext<'_>, palette: &Palette) -> Result<(), RenderError> {
        let geometry = self.geometry();
        let panel = self.frame.panel_rect(self.size_inside());
        let origin = LogicalPoint {
            x: panel.left,
            y: panel.top,
        };
        self.frame.draw_under(context, palette, self.style, panel)?;
        // The rows above the footer scroll under it on a short screen.
        let body = LogicalRect {
            bottom: origin.y + geometry.footer.top,
            ..panel
        };
        context.with_clip(body, |context| self.draw_body(context, palette, &geometry, origin))?;
        self.draw_footer(context, palette, &geometry, panel, origin)?;
        self.frame.draw_over(context, palette, self.style, panel)
    }

    fn draw_body(&self, context: &mut RenderContext<'_>, palette: &Palette, geometry: &Geometry, origin: LogicalPoint) -> Result<(), RenderError> {
        self.draw_media(context, palette, geometry, origin)?;
        self.draw_tiles(context, palette, geometry, origin)?;
        self.draw_strip(context, palette, geometry, origin)?;
        self.draw_calm_tiles(context, palette, geometry, origin)?;
        self.draw_volume_row(context, palette, geometry, origin)?;
        if let Some((viewport, _)) = geometry.mixer {
            let clip = shifted(viewport, origin);
            context.with_clip(clip, |context| self.draw_mixer(context, palette, geometry, origin))?;
        }
        self.draw_output(context, palette, geometry, origin)?;
        self.draw_network_row(context, palette, geometry, origin)?;
        self.draw_power_rows(context, palette, geometry, origin)?;
        self.draw_link_rows(context, palette, geometry, origin)
    }

    fn draw_media(&self, context: &mut RenderContext<'_>, palette: &Palette, geometry: &Geometry, origin: LogicalPoint) -> Result<(), RenderError> {
        let (Some(media), Some(row), Some(art), Some(play)) =
            (self.feed.media.as_ref(), geometry.media, geometry.media_art(), geometry.media_play())
        else {
            return Ok(());
        };
        let row = shifted(row, origin);
        let look = self.look(Target::MediaRow, false);
        draw_press_plate(context, palette, self.style, row, look)?;
        let palette = self.frame.plate_palette(palette, look.lit());
        draw_art(context, shifted(art, origin), Some(media), palette, self.style == BarStyle::Console)?;
        let words = |top: f32, height: f32| LogicalRect {
            left: origin.x + 56.0,
            top: row.top + top,
            right: origin.x + 304.0,
            bottom: row.top + top + height,
        };
        context.draw_text(media.title.as_str(), TextStyle::Body, words(6.0, 20.0), palette.text_primary, TextAlignment::Leading)?;
        context.draw_text(media.artist.as_str(), TextStyle::Caption, words(26.0, 16.0), palette.text_secondary, TextAlignment::Leading)?;
        self.focus_ring(context, palette, Target::MediaRow, row)?;
        let play = shifted(play, origin);
        let enabled = media.transport.toggles(media.playback);
        draw_press_plate(context, palette, self.style, play, self.look(Target::MediaPlay, !enabled))?;
        let glyph = if media.playback == Playback::Playing { &PAUSE } else { &PLAY };
        let ink = if enabled { palette.text_primary } else { palette.text_disabled };
        context.fill_glyph(glyph, centred_box(play, 16.0), ink)?;
        self.focus_ring(context, palette, Target::MediaPlay, play)
    }

    fn draw_volume_row(&self, context: &mut RenderContext<'_>, palette: &Palette, geometry: &Geometry, origin: LogicalPoint) -> Result<(), RenderError> {
        let volume = self.feed.volume;
        let muted = matches!(volume, VolumeShown::Level { muted: true, .. });
        let level = self.level_of(Target::Volume);
        let shown = match (volume, level) {
            (VolumeShown::Level { muted, .. }, Some(level)) => VolumeShown::Level { level, muted },
            (other, _) => other,
        };
        let mute = shifted(geometry.mute(), origin);
        let silent = !matches!(volume, VolumeShown::Level { .. });
        draw_press_plate(context, palette, self.style, mute, self.look(Target::Mute, silent))?;
        draw_volume(context, centred_box(mute, 20.0), shown, palette.text_primary, palette, self.finish())?;
        self.focus_ring(context, palette, Target::Mute, mute)?;
        let band = shifted(geometry.volume_slider(), origin);
        let look = SliderLook {
            hovered: self.hovered == Some(Target::Volume),
            dimmed: muted,
            disabled: silent || !self.feed.settable,
            ..SliderLook::default()
        };
        draw_slider(context, palette, self.style, band, f32::from(level.unwrap_or(0)) / 100.0, look)?;
        self.focus_ring(context, palette, Target::Volume, band)?;
        if let Some(level) = level {
            let colour = if muted { palette.text_tertiary } else { palette.text_primary };
            let text = shifted(geometry.level(), origin);
            context.draw_text(&level.to_string(), TextStyle::BarValue, text, colour, TextAlignment::Trailing)?;
        }
        if self.feed.mixer != MixerFeed::Off {
            let chevron = shifted(geometry.mixer_chevron(), origin);
            let glyph = if self.mixer_open() { &CHEVRON_UP } else { &CHEVRON_DOWN };
            let look = self.look(Target::Mixer, false);
            draw_icon_button(context, palette, self.style, chevron, (glyph, 16.0, palette.text_secondary), look)?;
            self.focus_ring(context, palette, Target::Mixer, chevron)?;
        }
        Ok(())
    }

    fn draw_mixer(&self, context: &mut RenderContext<'_>, palette: &Palette, geometry: &Geometry, origin: LogicalPoint) -> Result<(), RenderError> {
        for (index, line) in self.mixer_lines().iter().enumerate() {
            let Some(row) = geometry.mixer_row(index, self.scroll) else {
                continue;
            };
            let (mute, band, level_box) = Geometry::session_parts(row);
            self.draw_session(context, palette, line, [mute, band, level_box, row].map(|rect| shifted(rect, origin)))?;
        }
        Ok(())
    }

    fn draw_session(&self, context: &mut RenderContext<'_>, palette: &Palette, line: &MixerLine, [mute, band, level_box, row]: [LogicalRect; 4]) -> Result<(), RenderError> {
        let grey = line.ended || !line.settable;
        let target = Target::SessionMute(line.key);
        draw_press_plate(context, palette, self.style, mute, self.look(target, !line.settable))?;
        let icon = centred_box(mute, 24.0);
        let opacity = if grey { 0.5 } else { 1.0 };
        let pixels = context.dpi_scale().logical_to_physical(24.0).max(1) as u32;
        let drawn = match &line.icon {
            Some(of) if !line.system => context.draw_image(icon_key(of, pixels), icon, opacity)?,
            _ => false,
        };
        if !drawn {
            let ink = if grey { palette.text_disabled } else { palette.text_secondary };
            context.stroke_glyph(&SPEAKER, centred_box(mute, 20.0), ink, self.finish())?;
        }
        if line.muted {
            let badge = LogicalRect {
                left: mute.right - 12.0,
                top: mute.bottom - 12.0,
                right: mute.right + 2.0,
                bottom: mute.bottom + 2.0,
            };
            context.stroke_glyph(&MUTE_CROSS, badge, palette.text_primary, self.finish())?;
        }
        self.focus_ring(context, palette, target, mute)?;
        let name = if line.system { self.catalog.text(SYSTEM_SOUNDS) } else { line.name.as_str() };
        let words = LogicalRect {
            left: row.left + 56.0,
            top: row.top + 4.0,
            right: row.left + 344.0,
            bottom: row.top + 20.0,
        };
        let ink = if grey { palette.text_disabled } else { palette.text_primary };
        context.draw_text(name, TextStyle::Caption, words, ink, TextAlignment::Leading)?;
        if !line.settable {
            let note = LogicalRect { left: band.left, top: band.top, right: level_box.right, bottom: band.bottom + 4.0 };
            return context.draw_text(self.catalog.text(RUNS_AS_ADMINISTRATOR), TextStyle::Caption, note, palette.text_tertiary, TextAlignment::Leading);
        }
        let slider = Target::SessionVolume(line.key);
        let level = self.level_of(slider).unwrap_or(line.level);
        let look = SliderLook {
            hovered: self.hovered == Some(slider),
            dimmed: line.muted || line.ended,
            ..SliderLook::default()
        };
        draw_slider(context, palette, self.style, band, f32::from(level) / 100.0, look)?;
        self.focus_ring(context, palette, slider, band)?;
        context.draw_text(&level.to_string(), TextStyle::BarValue, level_box, ink, TextAlignment::Trailing)
    }

    fn draw_output(&self, context: &mut RenderContext<'_>, palette: &Palette, geometry: &Geometry, origin: LogicalPoint) -> Result<(), RenderError> {
        let row = shifted(geometry.output, origin);
        let label = match self.feed.volume {
            VolumeShown::NoOutput => self.catalog.text(VOLUME_NO_OUTPUT),
            _ if self.feed.device.is_empty() => self.catalog.text(OUTPUT_UNNAMED),
            _ => self.feed.device.as_str(),
        };
        let words = (label, self.catalog.text(OPENS_SOUND));
        let look = self.look(Target::Output, false);
        let palette = self.frame.plate_palette(palette, look.lit());
        draw_link_row(context, palette, self.style, row, words, look)?;
        let glyph = match self.feed.kind {
            OutputKind::Speakers => &SPEAKER,
            OutputKind::Headset => &HEADSET,
        };
        let glyph_box = LogicalRect {
            left: row.left + 8.0,
            right: row.left + 28.0,
            ..centred_box(row, 20.0)
        };
        context.stroke_glyph(glyph, glyph_box, palette.text_primary, self.finish())?;
        self.focus_ring(context, palette, Target::Output, row)
    }

    fn draw_footer(&self, context: &mut RenderContext<'_>, palette: &Palette, geometry: &Geometry, panel: LogicalRect, origin: LogicalPoint) -> Result<(), RenderError> {
        let footer = shifted(geometry.footer, origin);
        let base = Fill::Solid(palette.surface_base);
        context.with_clip(footer, |context| {
            if let Some((shape, wash)) = self.frame.glass_foot(panel) {
                return context.fill_shape(&shape, Fill::Solid(wash));
            }
            context.fill_shape(&panel_shape(self.style, panel), base)?;
            if self.frame.flush == Some(DockEdge::Bottom) {
                context.fill_shape(&Shape::Rect(corner_strip(panel, DockEdge::Bottom)), base)?;
            }
            Ok(())
        })?;
        let pixel = context.dpi_scale().device_pixel();
        let rule = LogicalRect { bottom: footer.top + pixel, ..footer };
        context.fill_rect(rule, palette.stroke_subtle)?;
        let gear = shifted(geometry.gear(), origin);
        let glyph = match self.style {
            BarStyle::Premium => &HEXWAY_SETTINGS,
            BarStyle::Console => &HEXWAY_SETTINGS_CONSOLE,
        };
        draw_icon_button(context, palette, self.style, gear, (glyph, 16.0, palette.text_secondary), self.look(Target::Gear, false))?;
        self.draw_footer_battery(context, palette, footer)?;
        self.focus_ring(context, palette, Target::Gear, gear)
    }
}

impl LayerPainter for QuickSettingsPainter<'_> {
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
