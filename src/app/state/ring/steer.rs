//! An open ring steered: what the keys hook heard and what its window's
//! pointer did, turned into the session's events, with positions brought to
//! the desktop's.

// -- Std Imports --
use std::time::Duration;

// -- Crate Imports --
use super::content::{RingFaces, RingItems, Shown};
use super::heard::session_key;
use super::pointer::{ClickPairs, PointerJump, pixels, point};
use crate::platform::{MouseButton, MouseEvent, PhysicalPoint, RingHeard, RingInput, ScreenRectangle};
use crate::ring::{Aim, Answer, Event, Key, Layout, Point, Rect, Screen, Session, Shape};
use crate::screen_tools::DoubleClick;
use crate::ui::{RingFace, ring_form};

/// The screen a ring opens on, and how it is drawn there.
#[derive(Clone, Copy, Debug)]
pub(super) struct RingPlace {
    pub(super) bounds: ScreenRectangle,
    /// Physical pixels per DIP.
    pub(super) scale: f64,
    pub(super) shape: Shape,
    /// The ring's size, 1.0 for medium.
    pub(super) size: f64,
}

/// The press that opens a ring, and what was in front at it.
#[derive(Clone, Copy, Debug)]
pub(super) struct RingPress {
    pub(super) at: Duration,
    pub(super) pointer: PhysicalPoint,
    /// The window in front, by its handle bits.
    pub(super) front: isize,
    /// A mouse press, not the shortcut's.
    pub(super) by_button: bool,
}

/// An open ring apart from its window.
pub(super) struct Steering {
    session: Session,
    faces: RingFaces,
    pub(super) place: RingPlace,
    press: RingPress,
    /// The keys hook speaks for this ring.
    hears_keys: bool,
    /// The buttons that went down on the ring and are not up yet.
    buttons: Vec<MouseButton>,
    /// The last move the ring made the pointer do.
    jump: Option<PointerJump>,
    clicks: ClickPairs,
}

impl Steering {
    /// A ring of `items` held open by `press`, and how far the pointer is to
    /// move to reach its centre, in physical pixels. `double_click` is the
    /// system's.
    pub(super) fn new(
        items: RingItems,
        place: RingPlace,
        press: RingPress,
        double_click: DoubleClick,
    ) -> (Steering, PhysicalPoint) {
        let bounds = Rect {
            left: f64::from(place.bounds.left),
            top: f64::from(place.bounds.top),
            right: f64::from(place.bounds.right),
            bottom: f64::from(place.bounds.bottom),
        };
        let screen = Screen { bounds, scale: place.scale };
        let RingItems { faces, slots, from } = items;
        // As it opens: a shape chosen meanwhile is the next ring's.
        let form = ring_form(place.shape, &faces.first, &faces.second);
        let (session, shift) = Session::open(slots, form, from, screen, place.size, press.at, point(press.pointer));
        let clicks = ClickPairs::new(double_click);
        let steering = Steering { session, faces, place, press, hears_keys: true, buttons: Vec::new(), jump: None, clicks };
        (steering, pixels(shift))
    }

    /// Take the same slots as `items` has them now. Returns what changed.
    pub(super) fn show(&mut self, items: RingItems) -> Shown {
        let slots = self.session.update(items.slots);
        let before = std::mem::replace(&mut self.faces, items.faces);
        let parent = self.session.parent();
        if before.shown(parent) != self.faces.shown(parent) || before.name(parent) != self.faces.name(parent) {
            Shown::InSight
        } else if slots || before != self.faces {
            Shown::OutOfSight
        } else {
            Shown::Same
        }
    }

    /// The pointer was moved to the ring's centre: a release heard before that
    /// is judged as if it had been there already.
    pub(super) fn pointer_jumped(&mut self, jump: PointerJump) {
        self.jump = Some(jump);
        self.clicks.jumped(jump.shift);
    }

    /// Whether the pointer, now at `place`, goes along when the ring in use
    /// changes: not from another screen, where the hand took it.
    pub(super) fn takes_along(&self, place: Option<PhysicalPoint>) -> bool {
        let bounds = self.place.bounds;
        place.is_none_or(|place| self.on_screen(PhysicalPoint { x: place.x - bounds.left, y: place.y - bounds.top }))
    }

    /// Windows refused to move the pointer by `shift`: the aim follows from
    /// where the pointer is.
    pub(super) fn move_refused(&mut self, shift: PhysicalPoint) {
        self.session.move_refused(point(shift));
    }

    /// No key is heard for this ring: no focus and no number is drawn, and it
    /// is picked by the mouse. Its shortcut's release is not heard either, so
    /// it stands open; a side button's still is.
    pub(super) fn stand_open(&mut self) -> Answer {
        self.hears_keys = false;
        if self.press.by_button {
            return if self.session.drop_keys() { Answer::Redraw } else { Answer::Nothing };
        }
        self.session.stand_open(false)
    }

    /// What the hooks `heard`, `front` being in front now. Whatever it was,
    /// over another window than at the press it only closes the ring. The side
    /// button's release is only for a ring its own press opened.
    pub(super) fn hear(&mut self, heard: RingHeard, front: isize) -> Answer {
        let wanted = match heard.input {
            RingInput::ButtonUp(_) | RingInput::ButtonUnheard => self.press.by_button,
            RingInput::ButtonDown(_) | RingInput::ClickDown(_) => false,
            _ => self.hears_keys,
        };
        if !wanted {
            return Answer::Nothing;
        }
        if self.left_behind(front) {
            return self.session.handle(heard.at, Event::Dismiss);
        }
        let event = match heard.input {
            RingInput::ShortcutReleased(Some(pointer)) => return self.release(heard.at, pointer),
            RingInput::ShortcutReleased(None) => Event::Dismiss,
            RingInput::ButtonUp(pointer) => return self.release(heard.at, pointer),
            RingInput::ButtonUnheard => return self.session.stand_open(self.hears_keys),
            RingInput::ShortcutWasUp => return self.session.stand_open(true),
            RingInput::Key(key) => Event::Key(session_key(key)),
            RingInput::OtherKey => Event::Key(Key::Other),
            RingInput::Unheard => return self.stand_open(),
            RingInput::ButtonDown(_) | RingInput::ClickDown(_) => return Answer::Nothing,
        };
        self.session.handle(heard.at, event)
    }

    /// What held the ring came up `at` a moment, with the pointer at `pointer`.
    fn release(&mut self, at: Duration, pointer: PhysicalPoint) -> Answer {
        let settled = self.jump.map_or(pointer, |jump| jump.settle(at, pointer));
        let answer = self.session.handle(at, Event::Release(point(settled)));
        if !self.hears_keys {
            self.session.drop_keys();
        }
        answer
    }

    /// The shortcut or the side button again.
    pub(super) fn press_again(&mut self, at: Duration) -> Answer {
        self.session.handle(at, Event::Press)
    }

    /// A pointer event of the ring's window, in its client pixels. A click
    /// acts as its button comes up, so neither half of it reaches the app
    /// below; one that comes up on another screen cancels.
    pub(super) fn on_mouse(&mut self, at: Duration, event: MouseEvent) -> Answer {
        let event = match event {
            MouseEvent::Moved { position } => Event::Move(self.on_desktop(position)),
            MouseEvent::Exited => Event::Leave,
            MouseEvent::Pressed { button, position, .. } => {
                self.button_went_down(button);
                if button == MouseButton::Left {
                    self.clicks.pressed(at, position);
                }
                return Answer::Nothing;
            }
            MouseEvent::Released { button, position, .. } if self.button_came_up(button) => match button {
                MouseButton::Left if self.on_screen(position) => {
                    let place = self.on_desktop(position);
                    if self.clicks.second() { Event::SecondClick(place) } else { Event::Click(place) }
                }
                MouseButton::Left | MouseButton::Right => Event::Dismiss,
                MouseButton::Middle => return Answer::Nothing,
            },
            MouseEvent::CaptureLost => {
                self.buttons.clear();
                return Answer::Nothing;
            }
            _ => return Answer::Nothing,
        };
        self.session.handle(at, event)
    }

    /// Whether a button that went down on the ring is still down.
    pub(super) fn button_down(&self) -> bool {
        !self.buttons.is_empty()
    }

    /// Note that `button` is up. Returns whether it went down on the ring.
    fn button_came_up(&mut self, button: MouseButton) -> bool {
        let before = self.buttons.len();
        self.buttons.retain(|down| *down != button);
        self.buttons.len() != before
    }

    /// Note a pointer event of the ring once it is closed. Returns whether the
    /// wait for its buttons starts afresh or ends: one went down, which no app
    /// is to see come up, or the last one is up.
    pub(super) fn buttons_changed(&mut self, event: MouseEvent) -> bool {
        match event {
            MouseEvent::Pressed { button, .. } => {
                self.button_went_down(button);
                true
            }
            MouseEvent::Released { button, .. } => self.button_came_up(button) && !self.button_down(),
            _ => false,
        }
    }

    fn button_went_down(&mut self, button: MouseButton) {
        if !self.buttons.contains(&button) {
            self.buttons.push(button);
        }
    }

    /// Whether `front` is another window than at the press: the person went
    /// elsewhere, so the ring closes and picks nothing.
    pub(super) fn left_behind(&self, front: isize) -> bool {
        front != self.press.front
    }

    pub(super) fn layout(&self) -> Layout {
        self.session.layout()
    }

    /// The slot or hub the pointer aims at.
    pub(super) fn aim(&self) -> Option<Aim> {
        self.session.aim()
    }

    /// The slot the keys have the focus on.
    pub(super) fn focus(&self) -> Option<usize> {
        self.session.focus()
    }

    pub(super) fn shows_numbers(&self) -> bool {
        self.session.shows_numbers()
    }

    /// The faces of the ring in use, one per cell of its layout.
    pub(super) fn shown_faces(&self) -> &[Option<RingFace>] {
        self.faces.shown(self.session.parent())
    }

    /// The faces of the first ring, then those of each second ring.
    pub(super) fn every_ring(&self) -> impl Iterator<Item = &[Option<RingFace>]> {
        std::iter::once(&self.faces.first).chain(&self.faces.second).map(Vec::as_slice)
    }

    /// What the hub of a second ring says: the item that opened it.
    pub(super) fn hub_words(&self) -> Option<&str> {
        self.faces.name(self.session.parent())
    }

    /// Under a second ring, where the first one's hub is from this ring's
    /// centre, in ring units.
    pub(super) fn first_hub(&self) -> Option<Point> {
        self.session.parent()?;
        let from = self.session.first_centre() - self.session.centre();
        let units = self.place.scale * self.place.size;
        Some(Point::new(from.x / units, from.y / units))
    }

    /// The ring's centre in its window, in physical pixels.
    pub(super) fn centre_in_window(&self) -> Point {
        let corner = PhysicalPoint { x: self.place.bounds.left, y: self.place.bounds.top };
        self.session.centre() - point(corner)
    }

    /// Whether a point of the window's client area, the whole screen, is on it.
    fn on_screen(&self, position: PhysicalPoint) -> bool {
        let bounds = self.place.bounds;
        (0..bounds.width()).contains(&position.x) && (0..bounds.height()).contains(&position.y)
    }

    fn on_desktop(&self, position: PhysicalPoint) -> Point {
        point(PhysicalPoint { x: self.place.bounds.left + position.x, y: self.place.bounds.top + position.y })
    }
}
