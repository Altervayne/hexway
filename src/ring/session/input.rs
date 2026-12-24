//! What each event does to an open ring, picking, keyboard focus and moving
//! between the two rings.

// -- Std Imports --
use std::time::Duration;

// -- Crate Imports --
use super::super::aim::Aim;
use super::super::geometry::{HUB_RADIUS, Layout, PUSH_DISTANCE, Point, slot_angle};
use super::super::place::place;
use super::{Answer, Choice, Key, Kind, Second, Session, TAP_TIME};

impl Session {
    // =====================
    //  Events.
    // =====================

    pub(super) fn close(&mut self) -> Answer {
        self.over = true;
        Answer::Close
    }

    pub(super) fn moved(&mut self, point: Point) -> Answer {
        // Moving the pointer onto a ring reports a move of its own, which must
        // not take over from the keys.
        if point == self.pointer {
            return Answer::Nothing;
        }
        self.pointer = point;
        self.left = false;
        let took_over = self.focus.take().is_some() | std::mem::take(&mut self.numbers);
        let aimed = self.aim_at(point);
        if let Some(Aim::Slot(index)) = aimed
            && self.centre().distance_to(point + self.offset) > PUSH_DISTANCE * self.units()
        {
            match self.kind(index) {
                Kind::Opens => return self.open_second(index, point + self.offset),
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
        if self.left || !self.screen.bounds.contains(point) {
            return self.release_outside(point);
        }
        let still = self.first.distance_to(point + self.offset) < HUB_RADIUS * self.units();
        if still && at.saturating_sub(self.pressed) < TAP_TIME {
            self.numbers = true;
            self.aim = None;
            // Q8, once it draws the focus and the numbers: focus the first slot here.
            return Answer::Redraw;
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
        self.focus = None;
        self.numbers = false;
        self.aim = self.aim_at(point);
        match self.aim {
            Some(Aim::Hub) => self.close(),
            Some(Aim::Slot(index)) => self.pick(index, point + self.offset).unwrap_or(Answer::Redraw),
            None => Answer::Redraw,
        }
    }

    pub(super) fn leave(&mut self) -> Answer {
        if !self.holding {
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
            Key::Digit(number) => match usize::from(number).checked_sub(1) {
                Some(index) if index < self.count() => self.pick_by_key(index),
                _ => Answer::Nothing,
            },
            Key::Escape | Key::Backspace if self.second.is_some() => {
                self.numbers = true;
                self.back()
            }
            Key::Escape | Key::Backspace | Key::Other => self.close(),
        }
    }

    // =====================
    //  Picking and focus.
    // =====================

    fn run(&mut self, index: usize) -> Answer {
        self.over = true;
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
            Kind::Opens => Some(self.open_second(index, at)),
            Kind::Back => Some(self.back()),
            Kind::Empty | Kind::Off => None,
        }
    }

    fn pick_by_key(&mut self, index: usize) -> Answer {
        // With no pointer to centre on, a second ring opens straight above.
        let above = self.first - Point::new(0.0, PUSH_DISTANCE * self.units());
        let opens = self.kind(index) == Kind::Opens;
        let answer = self.pick(index, above).unwrap_or(Answer::Nothing);
        if opens {
            self.numbers = true;
            self.focus = self.first_focus();
        }
        answer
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
        self.focus = next;
        self.numbers = true;
        self.aim = None;
        Answer::Redraw
    }

    // =====================
    //  The second ring.
    // =====================

    fn open_second(&mut self, parent: usize, at: Point) -> Answer {
        let count = self.leaves(parent).len() + 1;
        let extent = |from| Layout::new(self.shape, count, from).extent();
        // Back faces the first ring, and its direction depends on where this
        // ring lands: land it, turn it, then keep the turned ring on screen.
        let away = slot_angle(parent, self.slots.len(), self.first_from + 180.0);
        let landed = place(extent(away), at, self.screen, self.size);
        let from = if landed == self.first { away } else { landed.angle_to(self.first) };
        let centre = place(extent(from), landed, self.screen, self.size);
        self.second = Some(Second { centre, from, parent });
        self.arrive()
    }

    fn back(&mut self) -> Answer {
        self.second = None;
        self.arrive()
    }

    /// Settle on the ring now in use, the pointer going to its centre.
    fn arrive(&mut self) -> Answer {
        let shift = self.centre() - (self.pointer + self.offset);
        self.pointer = self.pointer + shift;
        self.aim = None;
        self.focus = None;
        Answer::Moved(shift)
    }
}
