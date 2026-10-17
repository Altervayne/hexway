//! The picker's keys, clicks and drags. A click picks at once; a drag on the
//! crop stage or the zoom slider shows its look as it goes and becomes one
//! edit when it ends; Ctrl+Z and Ctrl+Y walk Start's history as anywhere else.

// -- Crate Imports --
use super::crop::{CropDrag, dragged_focus, nudged, zoom_at};
use super::{PickerHit, PickerTab};
use crate::config::{IconMode, IconShape, TileAppearance, TileIcon, TileSize};
use crate::ui::glyphs::glyph_tokens::GLYPH_TOKENS;
use crate::ui::start::target::Target;
use crate::ui::start::{
    Start, StartButton, StartKey, StartKeyEvent, StartOutcome, StartPointerEvent,
};

/// The plate colours the picker offers, after "None".
pub(super) const PLATES: [&str; 8] = [
    "slate", "steel", "violet", "plum", "moss", "teal", "olive", "wine",
];

/// How far one wheel notch on the stage zooms, in percent.
const WHEEL_ZOOM_STEP: i32 = 10;

impl Start {
    /// A key while the picker is open, or `None` for one the rest of Start
    /// handles (undo and redo).
    pub(in crate::ui::start) fn picker_key(
        &mut self,
        event: StartKeyEvent,
    ) -> Option<StartOutcome> {
        let StartKeyEvent::Pressed { key, modifiers, .. } = event else {
            return Some(StartOutcome::unchanged());
        };
        let step = if modifiers.shift { 10 } else { 1 };
        let nudge = match key {
            StartKey::Escape => return Some(self.cancel_picker()),
            StartKey::Enter => return Some(self.close_picker()),
            StartKey::Undo | StartKey::Redo => return self.account_picker_walk(key == StartKey::Undo),
            StartKey::Left => (-step, 0),
            StartKey::Right => (step, 0),
            StartKey::Up => (0, -step),
            StartKey::Down => (0, step),
            _ => return Some(StartOutcome::unchanged()),
        };
        let look = self.picker_look()?;
        if look.mode != IconMode::Fill {
            return Some(StartOutcome::unchanged());
        }
        let focus = nudged(look.focus, nudge.0, nudge.1);
        Some(self.apply_look(TileAppearance { focus, ..look }))
    }

    /// A click on one of the picker's controls.
    pub(in crate::ui::start) fn picker_click(&mut self, hit: PickerHit) -> StartOutcome {
        let Some(look) = self.picker_look() else {
            return StartOutcome::unchanged();
        };
        let label = self
            .picker_tile()
            .map(|tile| tile.label)
            .unwrap_or_default();
        let new_look = match hit {
            PickerHit::Tab(index) => {
                if let Some(picker) = self.picker.open.as_mut() {
                    picker.tab = PickerTab::ALL[index.min(2)];
                }
                self.motion.menu_repaint();
                return StartOutcome::redraw(true);
            }
            PickerHit::Glyph(index) => TileAppearance {
                icon: Some(TileIcon::Glyph(GLYPH_TOKENS[index].0.to_owned())),
                mode: IconMode::Icon,
                ..look.clone()
            },
            PickerHit::Plate(index) => {
                let plated = matches!(look.icon, Some(TileIcon::Glyph(_) | TileIcon::Letters(_)));
                TileAppearance {
                    icon: if plated {
                        look.icon.clone()
                    } else {
                        Some(TileIcon::Glyph(GLYPH_TOKENS[0].0.to_owned()))
                    },
                    mode: IconMode::Icon,
                    plate: index.checked_sub(1).map(|at| PLATES[at].to_owned()),
                    ..look.clone()
                }
            }
            PickerHit::Letters => {
                let letters: String = match self.picking_for_account() {
                    true => self.alias_letters().unwrap_or_default(),
                    false => label.chars().filter(|c| c.is_alphanumeric()).take(2).collect(),
                };
                if letters.is_empty() {
                    return StartOutcome::unchanged();
                }
                TileAppearance {
                    icon: Some(TileIcon::Letters(letters)),
                    mode: IconMode::Icon,
                    plate: look.plate.clone().or_else(|| Some("violet".to_owned())),
                    ..look.clone()
                }
            }
            PickerHit::Choose => return self.choose_picture(),
            PickerHit::Mode(mode) => TileAppearance {
                mode,
                ..look.clone()
            },
            PickerHit::Shape(shape) => TileAppearance {
                shape,
                ..look.clone()
            },
            PickerHit::Recenter => TileAppearance {
                focus: (50, 50),
                zoom: 100,
                ..look.clone()
            },
            PickerHit::Remove => TileAppearance {
                icon: None,
                mode: IconMode::Icon,
                shape: IconShape::AsIs,
                focus: (50, 50),
                zoom: 100,
                ..look.clone()
            },
            PickerHit::Recent(index) => {
                let Some(name) = self.picker.recent.get(index).cloned() else {
                    return StartOutcome::unchanged();
                };
                let wide = matches!(self.picker_size(), TileSize::Wide | TileSize::Large) || self.picking_for_account();
                TileAppearance {
                    icon: Some(TileIcon::Image(name)),
                    mode: if wide { IconMode::Fill } else { IconMode::Icon },
                    ..look.clone()
                }
            }
            PickerHit::Reset => TileAppearance::default(),
            PickerHit::Scope(everywhere) => {
                if let Some(picker) = self.picker.open.as_mut() {
                    picker.everywhere = everywhere;
                    picker.transient = None;
                }
                self.motion.menu_repaint();
                return StartOutcome::redraw(true);
            }
            PickerHit::Done | PickerHit::Scrim => return self.close_picker(),
            PickerHit::Stage | PickerHit::Zoom | PickerHit::Panel => {
                return StartOutcome::unchanged();
            }
        };
        if new_look == look {
            return StartOutcome::unchanged();
        }
        self.apply_look(new_look)
    }

    /// The pointer while the picker is open: a drag on the stage or the zoom,
    /// and the wheel. `None` leaves the event to the rest of Start.
    pub(in crate::ui::start) fn picker_pointer(
        &mut self,
        event: &StartPointerEvent,
    ) -> Option<StartOutcome> {
        let picker = self.picker.open.as_ref()?;
        let (fit, track) = (picker.stage_fit, picker.zoom_track);
        let dragging = picker.drag;
        let look = self.picker_look()?;
        match *event {
            StartPointerEvent::Pressed {
                position,
                button: StartButton::Primary,
                ..
            } if look.mode == IconMode::Fill => {
                let drag = match self.hit_test(position) {
                    Some(Target::Picker(PickerHit::Stage)) => CropDrag::Focus {
                        from: position,
                        focus: look.focus,
                    },
                    Some(Target::Picker(PickerHit::Zoom)) => CropDrag::Zoom,
                    _ => return None,
                };
                let zoom = match drag {
                    CropDrag::Zoom => zoom_at(track, position.x),
                    CropDrag::Focus { .. } => look.zoom,
                };
                let picker = self.picker.open.as_mut()?;
                picker.drag = Some(drag);
                picker.transient = Some(TileAppearance { zoom, ..look });
                self.motion.menu_repaint();
                Some(StartOutcome::redraw(true))
            }
            StartPointerEvent::Moved { position } if dragging.is_some() => {
                let moved = match dragging? {
                    CropDrag::Focus { from, focus } => TileAppearance {
                        focus: dragged_focus(fit, from, position, focus),
                        ..look
                    },
                    CropDrag::Zoom => TileAppearance {
                        zoom: zoom_at(track, position.x),
                        ..look
                    },
                };
                let changed = Some(&moved) != picker.transient.as_ref();
                self.picker.open.as_mut()?.transient = Some(moved);
                self.motion.menu_repaint();
                Some(StartOutcome::redraw(changed))
            }
            StartPointerEvent::Released { .. } if dragging.is_some() => {
                let picker = self.picker.open.as_mut()?;
                picker.drag = None;
                let ended = picker.transient.take()?;
                self.pressed = None;
                Some(self.apply_look(ended))
            }
            StartPointerEvent::CaptureLost if dragging.is_some() => {
                let picker = self.picker.open.as_mut()?;
                picker.drag = None;
                picker.transient = None;
                self.motion.menu_repaint();
                Some(StartOutcome::redraw(true))
            }
            StartPointerEvent::Wheel { delta, .. } => {
                let over_stage = self.hover == Some(Target::Picker(PickerHit::Stage));
                if !over_stage || look.mode != IconMode::Fill || delta == 0 {
                    return Some(StartOutcome::unchanged());
                }
                let step = if delta > 0 {
                    WHEEL_ZOOM_STEP
                } else {
                    -WHEEL_ZOOM_STEP
                };
                let zoom = (i32::from(look.zoom) + step).clamp(100, 400) as u16;
                if zoom == look.zoom {
                    return Some(StartOutcome::unchanged());
                }
                Some(self.apply_look(TileAppearance { zoom, ..look }))
            }
            _ => None,
        }
    }
}
