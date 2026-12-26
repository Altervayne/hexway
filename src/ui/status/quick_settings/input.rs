//! The quick settings panel's input: the pointer in its window's DIPs, a
//! click as a press and a release on the same target (a radio tile turning
//! its radio on or off, a row opening Windows' own page), a slider following
//! the pointer from its press to its release, the wheel over the volume row
//! handed on as notches (the application moves the level under the bar
//! wheel's ear guard) and over the mixer scrolling it; and the keys while
//! the panel holds the focus: Tab and Shift+Tab walk the targets, the arrows
//! move a slider 2 (or the focus along a row), Page Up and Page Down 10, Home
//! and End to 0 and 100, Space or Enter press, Esc closes.

// -- Crate Imports --
use super::geometry::{Geometry, ROW};
use super::{QuickSettingsPanel, Target};
use crate::render::{LogicalPoint, LogicalRect};
use crate::ui::controls::{slider_track, slider_value_at};
use crate::ui::status::connection_view::{RadioName, RadioStateShown};
use crate::ui::status::panel_input::{
    MediaPanelCommand, PanelAction, PanelKey, PanelOutcome, PanelPointer, WindowsPage,
};
use crate::ui::status::status_view::{MixerFeed, VolumeShown};

/// One wheel notch, as Windows counts the wheel.
const NOTCH: i32 = 120;
/// How far a notch or an arrow moves a slider, and a page.
const STEP: i32 = 2;
const PAGE: i32 = 10;

impl QuickSettingsPanel {
    /// Fold a pointer event in.
    pub fn on_pointer(&mut self, event: PanelPointer) -> PanelOutcome {
        let before = (self.hovered, self.pressed);
        let panel = self.frame.panel_rect(self.size_inside());
        let local = |point: LogicalPoint| LogicalPoint {
            x: point.x - panel.left,
            y: point.y - panel.top,
        };
        match event {
            PanelPointer::Moved(point) => {
                let point = local(point);
                if let Some((target, _)) = self.drag {
                    return self.drag_to(target, point.x);
                }
                self.hovered = self.target_at(point);
            }
            PanelPointer::Exited => self.hovered = None,
            PanelPointer::Pressed(point) => {
                let point = local(point);
                self.keyboard = false;
                self.pressed = self.target_at(point);
                self.hovered = self.pressed;
                if let Some(target @ (Target::Volume | Target::SessionVolume(_))) = self.pressed {
                    self.focus = target;
                    self.drag = Some((target, self.level_of(target).unwrap_or(0)));
                    return self.drag_to(target, point.x);
                }
            }
            PanelPointer::Released(point) => {
                let point = local(point);
                let pressed = self.pressed.take();
                self.hovered = self.target_at(point);
                if self.drag.take().is_some() {
                    return PanelOutcome::redraw(true);
                }
                if let Some(target) = self.hovered.filter(|target| pressed == Some(*target)) {
                    return self.activate(target);
                }
            }
            PanelPointer::Menu(_) => return PanelOutcome::redraw(false),
            PanelPointer::Wheel { position, delta } => return self.on_wheel(local(position), delta),
        }
        PanelOutcome::redraw((self.hovered, self.pressed) != before)
    }

    /// Fold a key in.
    pub fn on_key(&mut self, key: PanelKey) -> PanelOutcome {
        self.keyboard = true;
        let slider = matches!(self.focus, Target::Volume | Target::SessionVolume(_));
        let step = match key {
            PanelKey::Escape => return PanelOutcome::closing(None),
            PanelKey::Enter | PanelKey::Space => return self.activate(self.focus),
            PanelKey::Tab { back } => {
                self.move_focus(back);
                return PanelOutcome::redraw(true);
            }
            PanelKey::Left | PanelKey::Down if slider => -STEP,
            PanelKey::Right | PanelKey::Up if slider => STEP,
            PanelKey::PageDown if slider => -PAGE,
            PanelKey::PageUp if slider => PAGE,
            PanelKey::Home if slider => -100,
            PanelKey::End if slider => 100,
            PanelKey::Left | PanelKey::Up => {
                self.move_focus(true);
                return PanelOutcome::redraw(true);
            }
            PanelKey::Right | PanelKey::Down => {
                self.move_focus(false);
                return PanelOutcome::redraw(true);
            }
            PanelKey::PageUp | PanelKey::PageDown | PanelKey::Home | PanelKey::End => {
                return PanelOutcome::redraw(true);
            }
            PanelKey::Copy => return PanelOutcome::redraw(false),
        };
        let level = self.level_of(self.focus).map_or(0, i32::from);
        self.set_level(self.focus, (level + step).clamp(0, 100) as u8)
    }

    /// The panel's size inside its window's margins.
    pub(super) fn size_inside(&self) -> crate::render::LogicalSize {
        crate::render::LogicalSize {
            width: super::geometry::WIDTH,
            height: self.geometry().height,
        }
    }

    /// What a click or a key on `target` does.
    fn activate(&mut self, target: Target) -> PanelOutcome {
        self.focus = target;
        let media = self.feed.media.as_ref().map(|media| media.token);
        match target {
            Target::MediaRow => PanelOutcome::asking(PanelAction::ShowMedia),
            Target::MediaPlay => match media {
                Some(token) => PanelOutcome::asking(PanelAction::Media {
                    token,
                    command: MediaPanelCommand::TogglePlayPause,
                }),
                None => PanelOutcome::default(),
            },
            Target::Mute => match self.feed.volume {
                VolumeShown::Level { muted, .. } => PanelOutcome::asking(PanelAction::SetMuted(!muted)),
                VolumeShown::Unknown | VolumeShown::NoOutput => PanelOutcome::default(),
            },
            Target::Mixer => {
                let open = !self.mixer_open();
                self.feed.mixer = if open { MixerFeed::Open(Vec::new()) } else { MixerFeed::Closed };
                self.scroll = 0.0;
                PanelOutcome::asking(PanelAction::Mixer(open))
            }
            Target::SessionMute(key) => match self.mixer_lines().iter().find(|line| line.key == key) {
                Some(line) if line.settable => {
                    PanelOutcome::asking(PanelAction::SetSessionMuted { key, muted: !line.muted })
                }
                _ => PanelOutcome::default(),
            },
            Target::Tile(name) => self.press_tile(name),
            Target::WifiList => PanelOutcome::closing(Some(PanelAction::OpenWindowsPage(WindowsPage::WifiList))),
            Target::KeepOff => PanelOutcome::asking(PanelAction::KeepBluetoothOff),
            Target::Quiet => PanelOutcome::asking(PanelAction::ToggleQuiet),
            Target::Focus => PanelOutcome::asking(PanelAction::ToggleFocus),
            Target::Output => PanelOutcome::closing(Some(PanelAction::OpenSoundSettings)),
            Target::EnergySaver => PanelOutcome::closing(Some(PanelAction::OpenWindowsPage(WindowsPage::EnergySaver))),
            Target::PowerMode => PanelOutcome::closing(Some(PanelAction::OpenWindowsPage(WindowsPage::PowerMode))),
            Target::Link(index) => {
                let page = [WindowsPage::Airplane, WindowsPage::DoNotDisturb, WindowsPage::NightLight];
                PanelOutcome::closing(page.get(index).copied().map(PanelAction::OpenWindowsPage))
            }
            Target::Gear => PanelOutcome::closing(Some(PanelAction::OpenQuickSettingsSettings)),
            Target::Volume | Target::SessionVolume(_) => PanelOutcome::redraw(true),
        }
    }

    /// A click on `name`'s tile: its radio's other state, unless it waits
    /// for Windows or is unavailable; Windows' own page for a radio Hexway
    /// may not set.
    fn press_tile(&mut self, name: RadioName) -> PanelOutcome {
        let Some(tile) = self.feed.radios.iter().find(|tile| tile.name == name) else {
            return PanelOutcome::default();
        };
        if !tile.settable {
            return PanelOutcome::closing(Some(PanelAction::OpenWindowsPage(WindowsPage::RadioSettings(name))));
        }
        if tile.pending.is_some() || tile.state == RadioStateShown::Unavailable {
            return PanelOutcome::redraw(true);
        }
        PanelOutcome::asking(PanelAction::ToggleRadio(name))
    }

    /// The level `target` shows now: the dragged thumb's while it moves.
    pub(super) fn level_of(&self, target: Target) -> Option<u8> {
        if let Some((_, level)) = self.drag.filter(|(dragged, _)| *dragged == target) {
            return Some(level);
        }
        match target {
            Target::Volume => match self.feed.volume {
                VolumeShown::Level { level, .. } => Some(level),
                VolumeShown::Unknown | VolumeShown::NoOutput => None,
            },
            Target::SessionVolume(key) => self.mixer_lines().iter().find(|line| line.key == key).map(|line| line.level),
            _ => None,
        }
    }

    /// Ask for `level` on the slider `target`, when it takes one.
    fn set_level(&mut self, target: Target, level: u8) -> PanelOutcome {
        match target {
            Target::Volume if self.feed.settable && matches!(self.feed.volume, VolumeShown::Level { .. }) => {
                PanelOutcome::asking(PanelAction::SetVolume(level))
            }
            Target::SessionVolume(key) if self.mixer_lines().iter().any(|line| line.key == key && line.settable) => {
                PanelOutcome::asking(PanelAction::SetSessionVolume { key, level })
            }
            _ => PanelOutcome::redraw(true),
        }
    }

    /// The dragged slider follows the pointer to `x`.
    fn drag_to(&mut self, target: Target, x: f32) -> PanelOutcome {
        let Some(band) = self.slider_band(target) else {
            return PanelOutcome::default();
        };
        let level = (slider_value_at(slider_track(band), x) * 100.0).round() as u8;
        if self.drag.is_some_and(|(_, shown)| shown == level) && self.pressed != Some(target) {
            return PanelOutcome::default();
        }
        self.drag = Some((target, level));
        self.pressed = None;
        self.set_level(target, level)
    }

    /// The band a slider answers in.
    pub(super) fn slider_band(&self, target: Target) -> Option<LogicalRect> {
        let geometry = self.geometry();
        match target {
            Target::Volume => Some(geometry.volume_slider()),
            Target::SessionVolume(key) => {
                let index = self.mixer_lines().iter().position(|line| line.key == key)?;
                let row = geometry.mixer_row(index, self.scroll)?;
                Some(Geometry::session_parts(row).1)
            }
            _ => None,
        }
    }

    fn on_wheel(&mut self, point: LogicalPoint, delta: i32) -> PanelOutcome {
        let total = self.wheel_rest + delta;
        self.wheel_rest = total % NOTCH;
        let notches = total / NOTCH;
        if notches == 0 {
            return PanelOutcome::default();
        }
        let geometry = self.geometry();
        let in_body = geometry.in_body(point);
        if in_body && geometry.mixer.is_some_and(|(viewport, _)| viewport.contains(point)) {
            let before = self.scroll;
            self.scroll -= notches as f32 * ROW;
            self.clamp_scroll();
            return PanelOutcome::redraw(self.scroll != before);
        }
        let settable = self.feed.settable && matches!(self.feed.volume, VolumeShown::Level { .. });
        if in_body && geometry.volume.contains(point) && settable {
            return PanelOutcome::asking(PanelAction::VolumeNotches(notches));
        }
        let before = self.body_scroll;
        self.body_scroll -= notches as f32 * ROW;
        self.clamp_scroll();
        PanelOutcome::redraw(self.body_scroll != before)
    }
}
