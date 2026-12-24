//! An open ring steered: what the keys hook heard and what its window's
//! pointer did, turned into the session's events, with positions brought to
//! the desktop's.

// -- Std Imports --
use std::time::Duration;

// -- Crate Imports --
use super::content::RingItems;
use crate::platform::{MouseButton, MouseEvent, PhysicalPoint, RingHeard, RingInput, RingKey, ScreenRectangle};
use crate::ring::{Aim, Answer, Event, Key, Layout, Point, Rect, Screen, Session, Shape};
use crate::ui::RingFace;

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
}

/// An open ring apart from its window.
pub(super) struct Steering {
    session: Session,
    pub(super) faces: Vec<Option<RingFace>>,
    pub(super) place: RingPlace,
    press: RingPress,
    /// The keys hook speaks for this ring.
    hears_keys: bool,
    /// The buttons that went down on the ring and are not up yet.
    buttons: Vec<MouseButton>,
    /// The last move the ring made the pointer do.
    jump: Option<PointerJump>,
}

/// A pointer moved by the ring itself.
#[derive(Clone, Copy, Debug)]
pub(super) struct PointerJump {
    /// When, on the clock of what is heard.
    pub(super) at: Duration,
    pub(super) from: PhysicalPoint,
    pub(super) shift: PhysicalPoint,
}

impl PointerJump {
    /// Where a pointer seen at `place`, `at` a moment, is once this move is
    /// counted in. The clock ticks slowly, so within the move's own tick the
    /// nearer end of it decides.
    fn settle(self, at: Duration, place: PhysicalPoint) -> PhysicalPoint {
        let moved = PhysicalPoint { x: place.x + self.shift.x, y: place.y + self.shift.y };
        let from = point(self.from);
        let to = from + point(self.shift);
        let nearer_from = point(place).distance_to(from) < point(place).distance_to(to);
        if at < self.at || at == self.at && nearer_from { moved } else { place }
    }
}

impl Steering {
    /// A ring of `items` held open by `press`, and how far the pointer is to
    /// move to reach its centre, in physical pixels.
    pub(super) fn new(items: RingItems, place: RingPlace, press: RingPress) -> (Steering, PhysicalPoint) {
        let bounds = Rect {
            left: f64::from(place.bounds.left),
            top: f64::from(place.bounds.top),
            right: f64::from(place.bounds.right),
            bottom: f64::from(place.bounds.bottom),
        };
        let screen = Screen { bounds, scale: place.scale };
        let RingItems { faces, slots, from } = items;
        let (session, shift) = Session::open(slots, place.shape, from, screen, place.size, press.at, point(press.pointer));
        (Steering { session, faces, place, press, hears_keys: true, buttons: Vec::new(), jump: None }, pixels(shift))
    }

    /// Show the same slots as `items` has them now. Returns whether anything
    /// changed.
    pub(super) fn show(&mut self, items: RingItems) -> bool {
        let changed = self.session.update(items.slots) | (self.faces != items.faces);
        self.faces = items.faces;
        changed
    }

    /// The pointer was moved to the ring's centre: a release heard before that
    /// is judged as if it had been there already.
    pub(super) fn pointer_jumped(&mut self, jump: PointerJump) {
        self.jump = Some(jump);
    }

    /// Windows refused to move the pointer by `shift`: the aim follows from
    /// where the pointer is.
    pub(super) fn move_refused(&mut self, shift: PhysicalPoint) {
        self.session.move_refused(point(shift));
    }

    /// No key is heard for this ring, its shortcut's release included: it
    /// stands open as after a tap, picked by the mouse.
    pub(super) fn stand_open(&mut self) -> Answer {
        self.hears_keys = false;
        self.end_as_tap()
    }

    fn end_as_tap(&mut self) -> Answer {
        let centre = self.session.resting_point();
        self.session.handle(self.press.at, Event::Release(centre))
    }

    /// What the keys hook `heard`, `front` being in front now. Whatever it
    /// was, over another window than at the press it only closes the ring.
    pub(super) fn hear(&mut self, heard: RingHeard, front: isize) -> Answer {
        if !self.hears_keys {
            return Answer::Nothing;
        }
        if self.left_behind(front) {
            return self.session.handle(heard.at, Event::Dismiss);
        }
        let event = match heard.input {
            RingInput::ShortcutReleased(pointer) => pointer.map_or(Event::Dismiss, |pointer| {
                let settled = self.jump.map_or(pointer, |jump| jump.settle(heard.at, pointer));
                Event::Release(point(settled))
            }),
            RingInput::ShortcutWasUp => return self.end_as_tap(),
            // No number is drawn beside a slot, so a digit picks nothing.
            RingInput::Key(RingKey::Digit(_)) => return Answer::Nothing,
            RingInput::Key(key) => Event::Key(session_key(key)),
            RingInput::OtherKey => Event::Key(Key::Other),
            RingInput::Unheard => return self.stand_open(),
            RingInput::ButtonDown(_) | RingInput::ButtonUp(_) => return Answer::Nothing,
        };
        self.session.handle(heard.at, event)
    }

    /// The shortcut again.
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
            MouseEvent::Pressed { button, .. } => {
                self.button_went_down(button);
                return Answer::Nothing;
            }
            MouseEvent::Released { button, position, .. } if self.button_came_up(button) => match button {
                MouseButton::Left if self.on_screen(position) => Event::Click(self.on_desktop(position)),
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

    /// The slot or hub that shows as aimed: by the pointer, or by the keys.
    pub(super) fn aim(&self) -> Option<Aim> {
        self.session.aim().or_else(|| self.session.focus().map(Aim::Slot))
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

fn point(pixels: PhysicalPoint) -> Point {
    Point::new(f64::from(pixels.x), f64::from(pixels.y))
}

/// A shift as whole pixels: the session places every centre on one.
pub(super) fn pixels(point: Point) -> PhysicalPoint {
    PhysicalPoint { x: point.x.round() as i32, y: point.y.round() as i32 }
}

fn session_key(key: RingKey) -> Key {
    match key {
        RingKey::Left => Key::Left,
        RingKey::Right => Key::Right,
        RingKey::Up => Key::Up,
        RingKey::Down => Key::Down,
        RingKey::Enter => Key::Enter,
        RingKey::Escape => Key::Escape,
        RingKey::Backspace => Key::Backspace,
        RingKey::Digit(number) => Key::Digit(number),
    }
}
