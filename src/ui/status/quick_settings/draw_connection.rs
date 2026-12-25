//! Drawing the quick settings panel's network and radios: the Wi-Fi and
//! Bluetooth tiles (their state, their wait for Windows, Wi-Fi's split to
//! Windows' own list), the strip under them asking to keep Bluetooth off or
//! saying Windows refused, and the network row with Windows' verdict and
//! today's rates. The network's name shows only when it was read, which
//! only happens when the person asked for it.

// -- Crate Imports --
use super::geometry::{Geometry, STRIP_LINE};
use super::{QuickSettingsPanel, Target};
use crate::render::theme::Palette;
use crate::render::{Error as RenderError, Fill, LogicalPoint, LogicalRect, RenderContext, Shape, TextAlignment, TextStyle};
use crate::ui::controls::{TileLook, centred_box, draw_toggle_tile};
use crate::ui::copy::{
    GUARD_QUESTION, KEEP_OFF, NETWORK_ETHERNET, NETWORK_INTERNET, NETWORK_NO_INTERNET, NETWORK_NOT_CONNECTED,
    NETWORK_RATES, NETWORK_WIFI, RADIO_BLUETOOTH, RADIO_CONNECTED, RADIO_OFF, RADIO_ON, RADIO_REFUSED,
    RADIO_TURNING_OFF, RADIO_TURNING_ON, RADIO_UNAVAILABLE, RADIO_WIFI,
};
use crate::ui::glyphs::network_glyphs::{BLUETOOTH, draw_network};
use crate::ui::status::connection_view::{LinkShown, NetworkShown, RadioName, RadioShown, RadioStateShown, RadioStrip};
use crate::ui::widgets::format_rate_compact;
use crate::ui::controls::wrap;
use crate::config::BarStyle;

/// A rect moved by `origin`.
fn shifted(rect: LogicalRect, origin: LogicalPoint) -> LogicalRect {
    LogicalRect {
        left: rect.left + origin.x,
        top: rect.top + origin.y,
        right: rect.right + origin.x,
        bottom: rect.bottom + origin.y,
    }
}

impl QuickSettingsPanel {
    /// The radio tiles, Wi-Fi then Bluetooth.
    pub(super) fn draw_tiles(
        &self,
        context: &mut RenderContext<'_>,
        palette: &Palette,
        geometry: &Geometry,
        origin: LogicalPoint,
    ) -> Result<(), RenderError> {
        for (tile, rect) in self.feed.radios.iter().zip(geometry.tiles) {
            let Some(rect) = rect.map(|rect| shifted(rect, origin)) else {
                continue;
            };
            let target = Target::Tile(tile.name);
            let wifi = tile.name == RadioName::WiFi;
            let look = TileLook {
                on: tile.state == RadioStateShown::On,
                unavailable: tile.state == RadioStateShown::Unavailable,
                hovered: self.hovered == Some(target),
                pressed: self.pressed == Some(target),
                split: wifi.then(|| (self.hovered == Some(Target::WifiList), self.pressed == Some(Target::WifiList))),
            };
            let name = self.catalog.text(if wifi { RADIO_WIFI } else { RADIO_BLUETOOTH });
            let state = self.tile_state(tile);
            let palette = self.frame.plate_palette(palette, !look.on);
            let ink = draw_toggle_tile(context, (palette, self.style), rect, (name, &state), look)?;
            let glyph = LogicalRect {
                left: rect.left + 12.0,
                top: rect.top + 12.0,
                right: rect.left + 32.0,
                bottom: rect.top + 32.0,
            };
            if wifi {
                draw_network(context, glyph, (&self.tile_network(tile), false), ink, palette, self.finish())?;
            } else {
                context.stroke_glyph(&BLUETOOTH, glyph, ink, self.finish())?;
            }
            self.focus_ring(context, palette, target, rect)?;
            if wifi {
                self.focus_ring(context, palette, Target::WifiList, Geometry::tile_split(rect))?;
            }
        }
        Ok(())
    }

    /// What a tile's second line says: its wait, unavailable, or its state;
    /// Wi-Fi says whether it is connected, by the network's name when read.
    fn tile_state(&self, tile: &RadioShown) -> String {
        let key = match (tile.pending, tile.state, tile.name) {
            (Some(true), ..) => RADIO_TURNING_ON,
            (Some(false), ..) => RADIO_TURNING_OFF,
            (None, RadioStateShown::Unavailable, _) => RADIO_UNAVAILABLE,
            (None, RadioStateShown::Off, _) => RADIO_OFF,
            (None, RadioStateShown::On, RadioName::Bluetooth) => RADIO_ON,
            (None, RadioStateShown::On, RadioName::WiFi) => match &self.feed.network {
                NetworkShown::Connected { link: LinkShown::Wireless, name: Some(name), .. } => {
                    return name.as_str().to_owned();
                }
                NetworkShown::Connected { link: LinkShown::Wireless, .. } => RADIO_CONNECTED,
                _ => NETWORK_NOT_CONNECTED,
            },
        };
        self.catalog.text(key).to_owned()
    }

    /// The network Wi-Fi's tile draws: the connection while it carries one,
    /// else nothing connected.
    fn tile_network(&self, tile: &RadioShown) -> NetworkShown {
        match &self.feed.network {
            NetworkShown::Connected { link: LinkShown::Wireless, .. } if tile.state == RadioStateShown::On => {
                self.feed.network.clone()
            }
            _ => NetworkShown::NotConnected,
        }
    }

    /// The strip under the tiles: the question and its button, or the
    /// refusal on as many lines as it takes.
    pub(super) fn draw_strip(
        &self,
        context: &mut RenderContext<'_>,
        palette: &Palette,
        geometry: &Geometry,
        origin: LogicalPoint,
    ) -> Result<(), RenderError> {
        let Some(strip) = geometry.strip.map(|strip| shifted(strip, origin)) else {
            return Ok(());
        };
        let shape = match self.style {
            BarStyle::Premium => Shape::RoundedRect { bounds: strip, radius: 8.0 },
            BarStyle::Console => Shape::Chamfer { bounds: strip, cut: 4.0 },
        };
        context.fill_shape(&shape, Fill::Solid(palette.surface_control))?;
        let line = |top: f32, right: f32| LogicalRect {
            left: strip.left + 12.0,
            top,
            right,
            bottom: top + 20.0,
        };
        if self.feed.strip == RadioStrip::Refused {
            let text = self.catalog.text(RADIO_REFUSED);
            let measure = |words: &str| context.measure_text(words, TextStyle::Caption).width;
            let lines = wrap(&measure, text, strip.width() - 24.0);
            for (index, words) in lines.iter().take(self.refusal_lines.max(1)).enumerate() {
                let top = strip.top + (STRIP_LINE - 20.0) / 2.0 + index as f32 * 16.0;
                context.draw_text(words, TextStyle::Caption, line(top, strip.right - 12.0), palette.text_primary, TextAlignment::Leading)?;
            }
            return Ok(());
        }
        let button = Geometry::strip_button(strip, self.keep_off_width);
        let middle = (strip.top + strip.bottom) / 2.0;
        let question = line(middle - 10.0, button.left - 8.0);
        context.draw_text(self.catalog.text(GUARD_QUESTION), TextStyle::Caption, question, palette.text_primary, TextAlignment::Leading)?;
        let look = self.look(Target::KeepOff, false);
        let fill = if look.pressed {
            palette.surface_pressed
        } else if look.hovered {
            palette.plate_hover
        } else {
            palette.surface_raised
        };
        let plate = Shape::RoundedRect { bounds: button, radius: 6.0 };
        if self.frame.glass.is_some() && look.lit() {
            // Its hover is an ink of its own, and the strip lies under it.
            context.fill_shape(&plate, Fill::Solid(palette.surface_raised))?;
        }
        context.fill_shape(&plate, Fill::Solid(fill))?;
        context.draw_text(self.catalog.text(KEEP_OFF), TextStyle::Caption, button, palette.text_primary, TextAlignment::Center)?;
        self.focus_ring(context, palette, Target::KeepOff, button)
    }

    /// The network row: its glyph, its kind or name over Windows' verdict,
    /// and today's rates at the end of the verdict's line.
    pub(super) fn draw_network_row(
        &self,
        context: &mut RenderContext<'_>,
        palette: &Palette,
        geometry: &Geometry,
        origin: LogicalPoint,
    ) -> Result<(), RenderError> {
        let row = shifted(geometry.network, origin);
        let glyph = LogicalRect {
            left: row.left + 8.0,
            right: row.left + 28.0,
            ..centred_box(row, 20.0)
        };
        draw_network(context, glyph, (&self.feed.network, false), palette.text_primary, palette, self.finish())?;
        let has_wifi = self.feed.radios.iter().any(|tile| tile.name == RadioName::WiFi);
        let (label, verdict) = match &self.feed.network {
            NetworkShown::Unknown => return Ok(()),
            NetworkShown::NotConnected => {
                let kind = self.catalog.text(if has_wifi { NETWORK_WIFI } else { NETWORK_ETHERNET });
                (kind.to_owned(), NETWORK_NOT_CONNECTED)
            }
            NetworkShown::Connected { link, internet, name } => {
                let kind = match link {
                    LinkShown::Wireless => NETWORK_WIFI,
                    LinkShown::Wired => NETWORK_ETHERNET,
                };
                let label = name.as_ref().map_or_else(|| self.catalog.text(kind).to_owned(), |name| name.as_str().to_owned());
                (label, if *internet { NETWORK_INTERNET } else { NETWORK_NO_INTERNET })
            }
        };
        let words = |top: f32, height: f32| LogicalRect {
            left: row.left + 36.0,
            top: row.top + top,
            right: row.right - 8.0,
            bottom: row.top + top + height,
        };
        context.draw_text(&label, TextStyle::Body, words(6.0, 20.0), palette.text_primary, TextAlignment::Leading)?;
        let verdict = self.catalog.text(verdict);
        let verdict_box = words(26.0, 16.0);
        let rates = self.feed.rates.filter(|_| matches!(self.feed.network, NetworkShown::Connected { .. }));
        let rates_text = rates.map(|(down, up)| {
            self.catalog.fill(NETWORK_RATES, [&format_rate_compact(down), &format_rate_compact(up)])
        });
        let rates_width = rates_text.as_ref().map_or(0.0, |text| context.measure_text(text, TextStyle::Caption).width.ceil());
        let verdict_room = LogicalRect {
            right: verdict_box.right - rates_width - 12.0,
            ..verdict_box
        };
        context.draw_text(verdict, TextStyle::Caption, verdict_room, palette.text_secondary, TextAlignment::Leading)?;
        match rates_text {
            Some(text) => context.draw_text(&text, TextStyle::Caption, verdict_box, palette.text_tertiary, TextAlignment::Trailing),
            None => Ok(()),
        }
    }
}
