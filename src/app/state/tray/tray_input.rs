//! The pointer on the bar's tray. A click is a press and a release on the
//! same icon, delivered to its app at the release; a press that moved 8 DIP
//! sends nothing. Left gives the app its click, a second within the double
//! click time its double click, right its menu (with the foreground, so the
//! menu holds the keyboard), middle its middle click; Shift with right opens
//! Hexway's own menu for the icon instead. The pointer passing over an icon
//! tells its app, at most every 250 ms, and entering the tray clears ghosts.
//! A click on an icon whose app is gone does nothing but remove it. A left
//! press on an icon may become its drag (`tray_drag`). Each press, whether it
//! made a click, and each gesture handed to an app but the pointer passing
//! over is a line of the click trace.

// -- Std Imports --
use std::time::{Duration, Instant};

// -- Crate Imports --
use super::super::AppState;
use super::super::start_close::StartClose;
use super::tray_drag::on_screen;
use super::{TrayPress, cell_id};
use crate::platform::{
    MouseButton, MouseEvent, PostedRequest, WindowHandle, cursor_position, deliver_tray_gesture, double_click_rect,
    double_click_time, trace_click,
};
use crate::render::LogicalPoint;
use crate::tray::{TrayGesture, callback_posts, click_gesture};
use crate::ui::TrayHit;

/// How far a press may move and still click, in DIPs.
const CLICK_SLOP: f32 = 8.0;
/// How often a pointer moving over one icon tells its app.
const HOVER_EVERY: Duration = Duration::from_millis(250);

impl AppState {
    /// A pointer event on `bar`: a press of any button over the tray is kept
    /// for its release; a right or middle press or release there is the
    /// tray's alone, and a left one goes on to the bar, which draws it and
    /// hands up its click. Returns whether the event was the tray's alone.
    pub(in crate::app::state) fn on_tray_mouse(&mut self, bar: WindowHandle, event: MouseEvent) -> bool {
        let Some(instance) = self.bar_for(bar) else {
            return false;
        };
        let position = match event {
            MouseEvent::Moved { position } | MouseEvent::Pressed { position, .. } | MouseEvent::Released { position, .. } => position,
            MouseEvent::Exited | MouseEvent::CaptureLost => {
                if event == MouseEvent::CaptureLost {
                    self.cancel_tray_drag();
                }
                self.tray.hovered = None;
                self.close_tray_popup();
                return false;
            }
            MouseEvent::Wheel { .. } => return false,
        };
        let at = instance.surface.to_bar_local(position);
        let hit = instance.bar.tray_at(at);
        let screen = on_screen(bar, position);
        match event {
            MouseEvent::Moved { .. } => {
                self.move_tray_drag(screen);
                self.follow_tray_hover(hit);
                false
            }
            MouseEvent::Released { button: MouseButton::Left, .. } => {
                self.end_tray_drag(screen);
                false
            }
            MouseEvent::Pressed { button, .. } => {
                trace_click(|| format!("bar {:?} tray {button:?} press on {hit:?}", self.bar_index(bar)));
                let Some(hit) = hit else {
                    self.tray.press = None;
                    return false;
                };
                self.tray.press = Some(TrayPress { bar, hit, button, at });
                if button == MouseButton::Left {
                    if let TrayHit::Icon(id) = hit {
                        self.begin_tray_drag(id, bar, position);
                    }
                    return false;
                }
                self.follow_card_hover(bar, true);
                self.close_flyout(true);
                self.status_press(bar, None);
                self.close_start(StartClose::GiveBack);
                true
            }
            MouseEvent::Released { button, modifiers, .. } if button != MouseButton::Left => {
                let Some(press) = self.tray.press.take() else {
                    return false;
                };
                let Some(TrayHit::Icon(id)) = hit.filter(|hit| clicked(&press, bar, *hit, button, at)) else {
                    trace_click(|| format!("bar {:?} tray {button:?} release on {hit:?}: no click", self.bar_index(bar)));
                    return true;
                };
                match button {
                    MouseButton::Right if modifiers.shift => self.open_tray_icon_menu(bar, at, id),
                    MouseButton::Right => self.deliver_tray_at_pointer(id, TrayGesture::ContextClick),
                    _ => self.deliver_tray_at_pointer(id, TrayGesture::MiddleClick),
                }
                true
            }
            _ => false,
        }
    }

    /// The bar handed up a left click on the icon `id` of `bar`: delivered
    /// unless the press moved, as a double click when it follows another.
    pub(in crate::app::state) fn on_tray_click(&mut self, bar: WindowHandle, id: u64) {
        let press = self.tray.press.take();
        let at = self.bar_for(bar).and_then(|instance| {
            let position = cursor_position()?;
            let origin = instance.handle.screen_bounds();
            let local = crate::platform::PhysicalPoint { x: position.x - origin.left, y: position.y - origin.top };
            Some(instance.surface.to_bar_local(local))
        });
        let still = match (press, at) {
            (Some(press), Some(at)) => clicked(&press, bar, TrayHit::Icon(id), MouseButton::Left, at),
            _ => press.is_some(),
        };
        if !still {
            trace_click(|| format!("bar {:?} tray icon {id}: the press moved or went elsewhere, no click", self.bar_index(bar)));
            return;
        }
        let gesture = self.left_click_gesture(id);
        self.deliver_tray_at_pointer(id, gesture);
    }

    /// What a left click on the icon `id` at the pointer is, after the last
    /// one on the bar or in the face: a click, or the second of a double.
    pub(in crate::app::state) fn left_click_gesture(&mut self, id: u64) -> TrayGesture {
        let at = cursor_position().map_or((0, 0), |point| (point.x, point.y));
        let limits = (double_click_time(), double_click_rect());
        let (gesture, kept) = click_gesture(self.tray.last_click, (id, at), Instant::now(), limits);
        self.tray.last_click = kept;
        gesture
    }

    pub(super) fn deliver_tray_at_pointer(&mut self, id: u64, gesture: TrayGesture) {
        let anchor = cursor_position().map_or((0, 0), |point| (point.x, point.y));
        self.deliver_tray(id, gesture, anchor);
    }

    /// Tell the icon `id`'s app of `gesture`, with `anchor` the screen point
    /// a version 4 app places its menu at.
    pub(in crate::app::state) fn deliver_tray(&mut self, id: u64, gesture: TrayGesture, anchor: (i32, i32)) {
        let Some(icon) = self.tray.live.icons.iter().find(|icon| cell_id(icon.key) == id) else {
            return;
        };
        let Some(callback) = icon.callback else {
            return;
        };
        let posts = callback_posts(icon.version, icon.uid, gesture, anchor);
        if posts.is_empty() {
            return;
        }
        let delivered = deliver_tray_gesture(icon.owner, icon.process, callback, &posts, gesture.grants_foreground());
        if gesture != TrayGesture::Hover {
            let (version, wire) = (icon.version, &posts);
            trace_click(|| format!("tray icon {id}: {gesture:?} forwarded, version {version} posts {wire:?}, {delivered:?}"));
        }
        match delivered {
            PostedRequest::Posted => {
                if self.tray.refused.contains(&id) {
                    self.tray.refused.retain(|refused| *refused != id);
                    self.refresh_tray();
                }
            }
            PostedRequest::Refused => {
                if !self.tray.refused.contains(&id) {
                    self.tray.refused.push(id);
                    self.refresh_tray();
                }
            }
            PostedRequest::Gone => self.prune_tray(),
            PostedRequest::Failed => {}
        }
    }

    /// The pointer moved over the tray: its app hears it, and entering the
    /// tray clears ghosts.
    fn follow_tray_hover(&mut self, hit: Option<TrayHit>) {
        let id = match hit {
            Some(TrayHit::Icon(id)) => Some(id),
            _ => None,
        };
        let entered = hit.is_some() && self.tray.hovered.is_none() && !self.tray.hover_in_tray;
        self.tray.hover_in_tray = hit.is_some();
        if entered {
            self.prune_tray();
        }
        let Some(id) = id else {
            self.tray.hovered = None;
            return;
        };
        let due = match self.tray.hovered {
            Some((last, at)) => last != id || at.elapsed() >= HOVER_EVERY,
            None => true,
        };
        if due {
            self.tray.hovered = Some((id, Instant::now()));
            self.deliver_tray_at_pointer(id, TrayGesture::Hover);
        }
    }

    /// The screen point a keyboard gesture anchors at: the main bar's
    /// chevron, else its first tray cell.
    pub(super) fn tray_keyboard_anchor(&self) -> Option<(i32, i32)> {
        let bar = self.bars.get(self.tray_bar()?)?;
        let rects = bar.bar.tray_rects();
        let rect = rects.chevron.or(rects.first)?;
        let scale = crate::render::DpiScale::from_dots_per_inch(bar.dpi);
        let origin = bar.handle.screen_bounds();
        let x = origin.left + scale.logical_to_physical((rect.left + rect.right) / 2.0);
        let y = origin.top + scale.logical_to_physical((rect.top + rect.bottom) / 2.0);
        Some((x, y))
    }
}

/// Whether a release of `button` on `hit` at `at` of `bar` finishes `press`
/// as a click: the same bar, element and button, and no further than the
/// slop from where it went down.
fn clicked(press: &TrayPress, bar: WindowHandle, hit: TrayHit, button: MouseButton, at: LogicalPoint) -> bool {
    let moved = ((at.x - press.at.x).powi(2) + (at.y - press.at.y).powi(2)).sqrt();
    press.bar == bar && press.hit == hit && press.button == button && moved < CLICK_SLOP
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::{TrayPress, clicked};
    use crate::platform::{MouseButton, WindowHandle};
    use crate::render::LogicalPoint;
    use crate::ui::TrayHit;

    #[test]
    fn a_click_needs_the_same_bar_element_and_button_and_less_than_eight_dip_of_travel() {
        let bar = WindowHandle::for_test(0x10);
        let press = TrayPress { bar, hit: TrayHit::Icon(7), button: MouseButton::Right, at: LogicalPoint { x: 100.0, y: 20.0 } };
        let near = LogicalPoint { x: 105.0, y: 25.0 };
        assert!(clicked(&press, bar, TrayHit::Icon(7), MouseButton::Right, near));
        assert!(!clicked(&press, bar, TrayHit::Icon(7), MouseButton::Right, LogicalPoint { x: 108.0, y: 20.0 }), "lifted for a drag");
        assert!(!clicked(&press, bar, TrayHit::Icon(8), MouseButton::Right, near), "another icon");
        assert!(!clicked(&press, bar, TrayHit::Icon(7), MouseButton::Middle, near), "another button");
        assert!(!clicked(&press, WindowHandle::for_test(0x20), TrayHit::Icon(7), MouseButton::Right, near), "another bar");
    }
}

