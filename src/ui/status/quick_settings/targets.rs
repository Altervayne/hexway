//! What the quick settings panel's pointer and keys land on: every target in
//! reading order, for Tab and the arrows, the target under a point, and the
//! scroll that brings the focused row into view on a short screen.

// -- Crate Imports --
use super::geometry::{Geometry, LINKS, ROW};
use super::{QuickSettingsPanel, Target};
use crate::render::{LogicalPoint, LogicalRect};
use crate::ui::status::connection_view::{RadioName, RadioStrip};
use crate::ui::status::status_view::MixerFeed;

impl QuickSettingsPanel {
    /// Every target in reading order, for Tab.
    pub(super) fn targets(&self) -> Vec<Target> {
        let mut targets = Vec::new();
        if self.feed.media.is_some() {
            targets.extend([Target::MediaRow, Target::MediaPlay]);
        }
        for tile in self.feed.radios.iter().take(2) {
            targets.push(Target::Tile(tile.name));
            if tile.name == RadioName::WiFi {
                targets.push(Target::WifiList);
            }
        }
        if self.feed.strip == RadioStrip::KeepOff {
            targets.push(Target::KeepOff);
        }
        targets.extend([Target::Quiet, Target::Focus, Target::Mute, Target::Volume]);
        if self.feed.mixer != MixerFeed::Off {
            targets.push(Target::Mixer);
        }
        for line in self.mixer_lines() {
            targets.push(Target::SessionMute(line.key));
            if line.settable {
                targets.push(Target::SessionVolume(line.key));
            }
        }
        targets.push(Target::Output);
        if self.feed.power.battery.is_some() {
            targets.push(Target::EnergySaver);
        }
        targets.push(Target::PowerMode);
        targets.extend((0..LINKS).map(Target::Link));
        targets.push(Target::Gear);
        targets
    }

    /// The target after (or before, `back`) the focused one, wrapping.
    pub(super) fn next_focus(&self, back: bool) -> Target {
        let targets = self.targets();
        let at = targets.iter().position(|target| *target == self.focus).unwrap_or(0);
        let count = targets.len().max(1);
        let next = if back { (at + count - 1) % count } else { (at + 1) % count };
        targets.get(next).copied().unwrap_or(self.focus)
    }

    /// Move the focus on (or back), and scroll the rows above the footer
    /// until the focused one shows.
    pub(super) fn move_focus(&mut self, back: bool) {
        self.focus = self.next_focus(back);
        let geometry = self.geometry();
        let Some(row) = self.focus_row(&geometry) else {
            return;
        };
        if row.top < 0.0 {
            self.body_scroll += row.top;
        } else if row.bottom > geometry.footer.top {
            self.body_scroll += row.bottom - geometry.footer.top;
        }
        self.clamp_scroll();
    }

    /// The row the focused target sits in, above the footer.
    fn focus_row(&self, geometry: &Geometry) -> Option<LogicalRect> {
        let tile = |name: RadioName| {
            let place = self.feed.radios.iter().take(2).position(|tile| tile.name == name)?;
            geometry.tiles[place]
        };
        match self.focus {
            Target::MediaRow | Target::MediaPlay => geometry.media,
            Target::Tile(name) => tile(name),
            Target::WifiList => tile(RadioName::WiFi),
            Target::KeepOff => geometry.strip,
            Target::Quiet => Some(geometry.calm[0]),
            Target::Focus => Some(geometry.calm[1]),
            Target::Mute | Target::Volume | Target::Mixer => Some(geometry.volume),
            Target::SessionMute(_) | Target::SessionVolume(_) => geometry.mixer.map(|(viewport, _)| viewport),
            Target::Output => Some(geometry.output),
            Target::EnergySaver => geometry.energy_saver,
            Target::PowerMode => Some(geometry.power_mode),
            Target::Link(index) => geometry.links.get(index).copied(),
            Target::Gear => None,
        }
    }

    /// The target under `point`, in the panel's DIPs. Only the footer's own
    /// targets take a point on the footer: the rows that scrolled under it
    /// take none.
    pub(super) fn target_at(&self, point: LogicalPoint) -> Option<Target> {
        let geometry = self.geometry();
        if !geometry.in_body(point) {
            return geometry.gear().contains(point).then_some(Target::Gear);
        }
        if geometry.media_play().is_some_and(|play| play.contains(point)) {
            return Some(Target::MediaPlay);
        }
        if geometry.media.is_some_and(|row| row.contains(point)) {
            return Some(Target::MediaRow);
        }
        for (tile, rect) in self.feed.radios.iter().zip(geometry.tiles).filter_map(|(tile, rect)| Some((tile, rect?))) {
            if tile.name == RadioName::WiFi && Geometry::tile_split(rect).contains(point) {
                return Some(Target::WifiList);
            }
            if rect.contains(point) {
                return Some(Target::Tile(tile.name));
            }
        }
        if let Some(strip) = geometry.strip.filter(|_| self.feed.strip == RadioStrip::KeepOff) {
            if Geometry::strip_button(strip, self.keep_off_width).contains(point) {
                return Some(Target::KeepOff);
            }
        }
        if let Some(index) = geometry.calm.iter().position(|tile| tile.contains(point)) {
            return Some([Target::Quiet, Target::Focus][index]);
        }
        if geometry.mute().contains(point) {
            return Some(Target::Mute);
        }
        if geometry.volume_slider().contains(point) {
            return Some(Target::Volume);
        }
        if self.feed.mixer != MixerFeed::Off && geometry.mixer_chevron().contains(point) {
            return Some(Target::Mixer);
        }
        if let Some((viewport, _)) = geometry.mixer.filter(|(viewport, _)| viewport.contains(point)) {
            let index = ((point.y - viewport.top + self.scroll) / ROW).floor() as usize;
            let line = self.mixer_lines().get(index)?;
            let row = geometry.mixer_row(index, self.scroll)?;
            let (mute, slider, _) = Geometry::session_parts(row);
            if mute.contains(point) {
                return Some(Target::SessionMute(line.key));
            }
            return (line.settable && slider.contains(point)).then_some(Target::SessionVolume(line.key));
        }
        if geometry.output.contains(point) {
            return Some(Target::Output);
        }
        if geometry.energy_saver.is_some_and(|row| row.contains(point)) {
            return Some(Target::EnergySaver);
        }
        if geometry.power_mode.contains(point) {
            return Some(Target::PowerMode);
        }
        geometry.links.iter().position(|row| row.contains(point)).map(Target::Link)
    }
}
