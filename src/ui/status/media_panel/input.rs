//! The media panel's input: a click as a press and a release on the same
//! target, the timeline seeking from its press to its release when the
//! player allows it, and the keys while the panel holds the focus: Space
//! plays or pauses wherever the focus is, Tab walks the targets (scrolling
//! the other sessions' rows to the one it lands on), Left and Right on the
//! timeline seek 5 seconds within the track, Enter presses, Esc closes; the
//! wheel over the rows scrolls them.

// -- Crate Imports --
use super::{MediaPanel, Target};
use crate::render::LogicalPoint;
use crate::ui::controls::{slider_track, slider_value_at};
use crate::ui::status::panel_input::{MediaPanelCommand, PanelAction, PanelKey, PanelOutcome, PanelPointer};
use crate::ui::status::status_view::MediaShown;

/// How far Left and Right seek, in milliseconds.
const SEEK_STEP: u64 = 5_000;
/// One wheel notch, as Windows counts the wheel.
const NOTCH: i32 = 120;

impl MediaPanel {
    /// Fold a pointer event in.
    pub fn on_pointer(&mut self, event: PanelPointer) -> PanelOutcome {
        let before = (self.hovered, self.pressed);
        let panel = self.frame.panel_rect(self.panel_size());
        let local = |point: LogicalPoint| LogicalPoint {
            x: point.x - panel.left,
            y: point.y - panel.top,
        };
        match event {
            PanelPointer::Moved(point) => {
                let point = local(point);
                if self.scrub.is_some() {
                    self.scrub = self.position_at(point.x);
                    return PanelOutcome::redraw(true);
                }
                self.hovered = self.target_at(point);
            }
            PanelPointer::Exited => self.hovered = None,
            PanelPointer::Pressed(point) => {
                let point = local(point);
                self.keyboard = false;
                self.pressed = self.target_at(point);
                self.hovered = self.pressed;
                if self.pressed == Some(Target::Timeline) {
                    self.focus = Target::Timeline;
                    self.scrub = self.position_at(point.x);
                    return PanelOutcome::redraw(true);
                }
            }
            PanelPointer::Released(point) => {
                let point = local(point);
                let pressed = self.pressed.take();
                self.hovered = self.target_at(point);
                if let Some(position) = self.scrub.take() {
                    return self.command(MediaPanelCommand::Seek(position));
                }
                if let Some(target) = self.hovered.filter(|target| pressed == Some(*target)) {
                    return self.activate(target);
                }
            }
            PanelPointer::Menu(_) => return PanelOutcome::redraw(false),
            PanelPointer::Wheel { delta, .. } => return self.on_wheel(delta),
        }
        PanelOutcome::redraw((self.hovered, self.pressed) != before)
    }

    /// Fold a key in.
    pub fn on_key(&mut self, key: PanelKey) -> PanelOutcome {
        self.keyboard = true;
        match key {
            PanelKey::Escape => PanelOutcome::closing(None),
            PanelKey::Space => self.activate(Target::Play),
            PanelKey::Enter => self.activate(self.focus),
            PanelKey::Tab { back } => {
                self.focus = self.next_focus(back);
                if let Target::Row(token) | Target::RowPlay(token) = self.focus {
                    self.reveal(token);
                }
                PanelOutcome::redraw(true)
            }
            PanelKey::Left | PanelKey::Right if self.focus == Target::Timeline => {
                let Some(timeline) = self.seekable().and_then(|large| large.timeline) else {
                    return PanelOutcome::redraw(true);
                };
                let elapsed = timeline.elapsed_at(self.now).as_millis() as u64;
                let length = timeline.duration.map_or(u64::MAX, |duration| duration.as_millis() as u64);
                let position = if key == PanelKey::Left {
                    elapsed.saturating_sub(SEEK_STEP)
                } else {
                    elapsed.saturating_add(SEEK_STEP).min(length)
                };
                self.command(MediaPanelCommand::Seek(position))
            }
            _ => PanelOutcome::redraw(true),
        }
    }

    /// What a click or a key on `target` does.
    fn activate(&mut self, target: Target) -> PanelOutcome {
        self.focus = target;
        let large = self.large().map(|large| (large.token, large.transport, large.playback));
        match target {
            Target::AppChip => match large {
                Some((token, ..)) => PanelOutcome::closing(Some(PanelAction::GoToPlayer(token))),
                None => PanelOutcome::default(),
            },
            Target::Play => match large {
                Some((_, transport, playback)) if transport.toggles(playback) => {
                    self.command(MediaPanelCommand::TogglePlayPause)
                }
                _ => PanelOutcome::redraw(true),
            },
            Target::Previous if large.is_some_and(|(_, transport, _)| transport.previous) => {
                self.command(MediaPanelCommand::Previous)
            }
            Target::Next if large.is_some_and(|(_, transport, _)| transport.next) => self.command(MediaPanelCommand::Next),
            Target::Row(token) => {
                self.expanded = Some(token);
                self.focus = Target::Play;
                PanelOutcome::redraw(true)
            }
            Target::RowPlay(token) => PanelOutcome::asking(PanelAction::Media {
                token,
                command: MediaPanelCommand::TogglePlayPause,
            }),
            Target::Previous | Target::Next | Target::Timeline => PanelOutcome::redraw(true),
        }
    }

    /// Send the large session `command`.
    fn command(&self, command: MediaPanelCommand) -> PanelOutcome {
        match self.large() {
            Some(large) => PanelOutcome::asking(PanelAction::Media {
                token: large.token,
                command,
            }),
            None => PanelOutcome::default(),
        }
    }

    /// The large session, when its player allows seeking and it has a length.
    pub(super) fn seekable(&self) -> Option<&MediaShown> {
        self.large()
            .filter(|large| large.transport.seek && large.timeline.is_some_and(|timeline| timeline.duration.is_some()))
    }

    /// The position under `x` on the timeline, in milliseconds.
    fn position_at(&self, x: f32) -> Option<u64> {
        let duration = self.seekable()?.timeline?.duration?;
        let fraction = slider_value_at(slider_track(MediaPanel::timeline_band()), x);
        Some((duration.as_millis() as f64 * f64::from(fraction)) as u64)
    }

    /// The target under `point`, in the panel's DIPs.
    fn target_at(&self, point: LogicalPoint) -> Option<Target> {
        let large = self.large()?;
        if self.app_chip().contains(point) && !large.app_name.is_empty() {
            return Some(Target::AppChip);
        }
        if self.seekable().is_some() && MediaPanel::timeline_band().contains(point) {
            return Some(Target::Timeline);
        }
        for target in [Target::Previous, Target::Play, Target::Next] {
            if self.transport(target).contains(point) {
                return Some(target);
            }
        }
        for (slot, session) in self.others_in_view() {
            if MediaPanel::row_play(slot).contains(point) {
                return Some(Target::RowPlay(session.token));
            }
            if MediaPanel::row(slot).contains(point) {
                return Some(Target::Row(session.token));
            }
        }
        None
    }

    /// The wheel scrolls the other sessions' rows, a row a notch.
    fn on_wheel(&mut self, delta: i32) -> PanelOutcome {
        let total = self.wheel_rest + delta;
        self.wheel_rest = total % NOTCH;
        let notches = total / NOTCH;
        let before = self.first_row;
        self.first_row = if notches > 0 {
            self.first_row.saturating_sub(notches as usize)
        } else {
            self.first_row.saturating_add(notches.unsigned_abs() as usize)
        };
        self.clamp_rows();
        PanelOutcome::redraw(self.first_row != before)
    }

    /// Every target in reading order, for Tab.
    pub(super) fn targets(&self) -> Vec<Target> {
        let mut targets = vec![Target::AppChip];
        if self.seekable().is_some() {
            targets.push(Target::Timeline);
        }
        targets.extend([Target::Previous, Target::Play, Target::Next]);
        for session in self.others() {
            targets.extend([Target::Row(session.token), Target::RowPlay(session.token)]);
        }
        targets
    }

    fn next_focus(&self, back: bool) -> Target {
        let targets = self.targets();
        let at = targets.iter().position(|target| *target == self.focus).unwrap_or(0);
        let count = targets.len().max(1);
        let next = if back { (at + count - 1) % count } else { (at + 1) % count };
        targets.get(next).copied().unwrap_or(self.focus)
    }
}
