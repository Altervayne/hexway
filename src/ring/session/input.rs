//! What each event does to an open ring, picking and keyboard focus.

// -- Std Imports --
use std::time::Duration;

// -- Crate Imports --
use super::super::aim::Aim;
use super::super::geometry::{HUB_RADIUS, PUSH_DISTANCE, Point};
use super::{Answer, Choice, Key, Kind, NUDGE, PUSH_TIME, Session, TAP_TIME};

impl Session {
    // =====================
    //  Events.
    // =====================

    pub(super) fn close(&mut self) -> Answer {
        self.over = true;
        Answer::Close
    }

    pub(super) fn moved(&mut self, at: Duration, point: Point) -> Answer {
        // Moving the pointer onto a ring reports a move of its own, which must
        // not take over from the keys.
        if point == self.pointer {
            return Answer::Nothing;
        }
        self.pointer = point;
        self.left = false;
        if self.focus.is_some() && self.rest.distance_to(point) <= NUDGE * self.screen.scale {
            return Answer::Nothing;
        }
        let took_over = self.drop_keys();
        let aimed = self.aim_at(point);
        if let Some(Aim::Slot(index)) = aimed
            && self.centre().distance_to(point + self.offset) > PUSH_DISTANCE * self.units()
        {
            match self.kind(index) {
                Kind::Opens => return self.open_second(index, point + self.offset, Some(at)),
                Kind::Back => return self.back(),
                _ => {}
            }
        }
        let changed = aimed != self.aim;
        self.aim = aimed;
        if changed || took_over { Answer::Redraw } else { Answer::Nothing }
    }

    pub(super) fn release(&mut self, at: Duration, point: Point) -> Answer {
        if !std::mem::take(&mut self.holding) {
            return Answer::Nothing;
        }
        self.pointer = point;
        if self.second.and_then(|second| second.pushed).is_some_and(|pushed| at.saturating_sub(pushed) <= PUSH_TIME) {
            return self.end_push(point);
        }
        if self.left || !self.screen.bounds.contains(point) {
            return self.release_outside(point);
        }
        let still = self.first.distance_to(point + self.offset) < HUB_RADIUS * self.units();
        if still && at.saturating_sub(self.pressed) < TAP_TIME {
            return self.rest_on_keys();
        }
        // Keys used during the hold leave the ring open for Enter.
        if self.focus.is_some() {
            return Answer::Redraw;
        }
        let picked = match self.aim_at(point) {
            Some(Aim::Slot(index)) => self.pick(index, point + self.offset),
            _ => None,
        };
        picked.unwrap_or_else(|| self.close())
    }

    /// The release that ends a push leaves the second ring open. Off the
    /// screen, the pointer is known to have left.
    fn end_push(&mut self, point: Point) -> Answer {
        self.left |= !self.screen.bounds.contains(point);
        if self.focus.is_none() {
            self.aim = self.aim_at(point);
        }
        Answer::Redraw
    }

    /// The shortcut is up, but nobody heard where or when: the ring in use
    /// stands open, wherever the pointer is, and nothing is picked. With `keys`
    /// still heard it stands as after a tap, else for the mouse alone.
    pub(crate) fn stand_open(&mut self, keys: bool) -> Answer {
        let held = !self.over && std::mem::take(&mut self.holding);
        match keys {
            true if held => self.rest_on_keys(),
            false if self.drop_keys() | held => Answer::Redraw,
            _ => Answer::Nothing,
        }
    }

    /// Open with no key held: the keys have the focus, on the top item unless
    /// they were used already.
    fn rest_on_keys(&mut self) -> Answer {
        self.take_focus(self.focus.or_else(|| self.first_focus()));
        Answer::Redraw
    }

    /// The release off the ring's screen always closes: nothing would see the
    /// pointer leave again. It runs what was lit, or what it points at, unless
    /// the keys had the focus.
    fn release_outside(&mut self, point: Point) -> Answer {
        if self.focus.is_some() {
            return self.close();
        }
        let lit = match self.aim {
            Some(Aim::Slot(index)) if self.kind(index) != Kind::Off => Some(index),
            _ => None,
        };
        let index = lit.or(match self.aim_at(point) {
            Some(Aim::Slot(index)) => Some(index),
            _ => None,
        });
        match index.filter(|&index| self.kind(index) == Kind::Ready) {
            Some(index) => self.run(index),
            None => self.close(),
        }
    }

    pub(super) fn click(&mut self, point: Point) -> Answer {
        self.pointer = point;
        self.drop_keys();
        self.aim = self.aim_at(point);
        let answer = match self.aim {
            Some(Aim::Hub) => self.close(),
            Some(Aim::Slot(index)) => self.pick(index, point + self.offset).unwrap_or(Answer::Redraw),
            None => Answer::Redraw,
        };
        self.turned_by_click = matches!(answer, Answer::Moved(_));
        answer
    }

    pub(super) fn leave(&mut self) -> Answer {
        // A ring left open while the pointer was away already knows.
        if !self.holding && !self.left {
            return self.close();
        }
        self.left = true;
        Answer::Nothing
    }

    pub(super) fn key(&mut self, key: Key) -> Answer {
        match key {
            Key::Right | Key::Down => self.step(true),
            Key::Left | Key::Up => self.step(false),
            Key::Enter => match self.focus {
                Some(index) => self.pick_by_key(index),
                None => Answer::Nothing,
            },
            // A number that is not drawn picks nothing.
            Key::Digit(_) if !self.numbers => Answer::Nothing,
            Key::Digit(number) => match usize::from(number).checked_sub(1) {
                Some(index) if index < self.count() => self.pick_by_key(index),
                _ => Answer::Nothing,
            },
            Key::Escape | Key::Backspace if self.second.is_some() => self.back_by_key(),
            Key::Escape | Key::Backspace | Key::Other => self.close(),
        }
    }

    // =====================
    //  Picking and focus.
    // =====================

    fn run(&mut self, index: usize) -> Answer {
        self.over = true;
        // What runs shows lit, whichever hand picked it.
        self.focus = None;
        self.aim = Some(Aim::Slot(index));
        Answer::Run(match self.second {
            Some(second) => Choice { slot: second.parent, inner: Some(index - 1) },
            None => Choice { slot: index, inner: None },
        })
    }

    /// Pick slot `index`, a second ring centring on `at`. None when the slot
    /// does nothing.
    fn pick(&mut self, index: usize, at: Point) -> Option<Answer> {
        match self.kind(index) {
            Kind::Ready => Some(self.run(index)),
            Kind::Opens => Some(self.open_second(index, at, None)),
            Kind::Back => Some(self.back()),
            Kind::Empty | Kind::Off => None,
        }
    }

    fn pick_by_key(&mut self, index: usize) -> Answer {
        match self.kind(index) {
            Kind::Ready => self.run(index),
            Kind::Opens => {
                let answer = self.open_second(index, self.beside_first(index), None);
                self.take_focus(self.first_focus());
                answer
            }
            Kind::Back => self.back_by_key(),
            Kind::Empty | Kind::Off => Answer::Nothing,
        }
    }

    /// Back on the first ring, the focus on the item that opened the second.
    fn back_by_key(&mut self) -> Answer {
        let parent = self.parent();
        let answer = self.back();
        self.take_focus(parent);
        answer
    }

    /// The keys have the focus, on `slot`, and draw their numbers. The pointer
    /// takes over once it is far enough from where it stands now.
    fn take_focus(&mut self, slot: Option<usize>) {
        if self.focus.is_none() {
            self.rest = self.pointer;
        }
        self.focus = slot;
        self.numbers = true;
        self.aim = None;
    }

    /// The first slot that can be focused, clockwise from the top. A second
    /// ring starts past Back.
    fn first_focus(&self) -> Option<usize> {
        let past_back = usize::from(self.second.is_some());
        (past_back..self.count())
            .find(|&index| self.kind(index) != Kind::Empty)
            .or(self.second.map(|_| 0))
    }

    fn step(&mut self, clockwise: bool) -> Answer {
        let count = self.count();
        let next = match self.focus {
            None => self.first_focus(),
            Some(focus) => (1..=count)
                .map(|step| if clockwise { (focus + step) % count } else { (focus + count - step) % count })
                .find(|&index| self.kind(index) != Kind::Empty),
        };
        self.take_focus(next);
        Answer::Redraw
    }
}
