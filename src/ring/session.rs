//! One open ring: held or tapped, on its first or its second ring, aimed by the
//! pointer or focused by the keys. The host hands it each event with its time
//! and carries out the answer. Once it answers `Run` or `Close` it is over and
//! ignores the rest.

mod events;
mod input;
mod second;
#[cfg(test)]
mod signpost_tests;

// -- Std Imports --
use std::time::Duration;

// -- Crate Imports --
use super::aim::{Aim, aim};
use super::geometry::{HUB_RADIUS, Layout, PUSH_DISTANCE, Point};
use super::place::{Screen, place};
use super::signposts::Form;
pub(crate) use events::{Answer, Choice, Event, Key, Leaf, Slot};

/// A release sooner than this, with the pointer still inside the hub's radius,
/// is a tap.
const TAP_TIME: Duration = Duration::from_millis(220);
/// A release this soon after a push into a second ring is the push's own end:
/// it picks nothing.
const PUSH_TIME: Duration = Duration::from_millis(250);
/// How far, in DIPs, the pointer moves before it takes over from the keys.
const NUDGE: f64 = 6.0;

#[derive(Clone, Copy, Debug)]
struct Second {
    centre: Point,
    from: f64,
    parent: usize,
    /// When pushing past the first ring opened it, if that did.
    pushed: Option<Duration>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Kind {
    Empty,
    Off,
    Ready,
    Opens,
    Back,
}

impl From<Leaf> for Kind {
    fn from(leaf: Leaf) -> Self {
        match leaf {
            Leaf::Empty => Self::Empty,
            Leaf::Ready => Self::Ready,
            Leaf::Off => Self::Off,
        }
    }
}

#[derive(Debug)]
pub(crate) struct Session {
    slots: Vec<Slot>,
    form: Form,
    first_from: f64,
    screen: Screen,
    size: f64,
    first: Point,
    second: Option<Second>,
    pressed: Duration,
    holding: bool,
    // Added to a pointer position to judge it against the ring: not zero only
    // once a pointer move was refused.
    offset: Point,
    pointer: Point,
    left: bool,
    aim: Option<Aim>,
    focus: Option<usize>,
    // Where the pointer stood when the keys took the focus.
    rest: Point,
    numbers: bool,
    // The last click opened or left a second ring.
    turned_by_click: bool,
    over: bool,
}

impl Session {
    /// Open held, at the `pointer` of the press, the first slot at `from` degrees
    /// clockwise from up. The second value is how far
    /// the pointer is to move to reach the ring's centre.
    pub(crate) fn open(
        slots: Vec<Slot>,
        form: Form,
        from: f64,
        screen: Screen,
        size: f64,
        pressed: Duration,
        pointer: Point,
    ) -> (Self, Point) {
        let first = place(form.layout(None, slots.len(), from).extent(), pointer, screen, size);
        let shift = first - pointer;
        let session = Self {
            slots,
            form,
            first_from: from,
            screen,
            size,
            first,
            second: None,
            pressed,
            holding: true,
            offset: Point::default(),
            pointer: first,
            left: false,
            aim: None,
            focus: None,
            rest: first,
            numbers: false,
            turned_by_click: false,
            over: false,
        };
        (session, shift)
    }

    /// Windows refused the pointer move of `shift`: the aim shifts instead.
    pub(crate) fn move_refused(&mut self, shift: Point) {
        self.offset = self.offset + shift;
        self.pointer = self.pointer - shift;
        self.rest = self.rest - shift;
    }

    /// No key is heard from now on: nothing is drawn for the keys. Returns
    /// whether anything was.
    pub(crate) fn drop_keys(&mut self) -> bool {
        self.focus.take().is_some() | std::mem::take(&mut self.numbers)
    }

    /// The same slots, some of them ready or gone since. Returns whether any
    /// is.
    pub(crate) fn update(&mut self, slots: Vec<Slot>) -> bool {
        let changed = slots.len() == self.slots.len() && slots != self.slots;
        if changed {
            self.slots = slots;
        }
        changed
    }

    pub(crate) fn handle(&mut self, at: Duration, event: Event) -> Answer {
        if self.over {
            return Answer::Nothing;
        }
        match event {
            Event::Press | Event::Dismiss | Event::Key(Key::Other) => self.close(),
            Event::Release(point) => self.release(at, point),
            Event::Move(point) => self.moved(at, point),
            // It would land on the hub of the ring the first one turned to.
            Event::SecondClick(_) if std::mem::take(&mut self.turned_by_click) => Answer::Nothing,
            Event::Click(point) | Event::SecondClick(point) => self.click(point),
            Event::Key(key) => self.key(key),
            Event::Leave => self.leave(),
        }
    }

    // =====================
    //  What is drawn.
    // =====================

    /// The centre of the ring in use.
    pub(crate) fn centre(&self) -> Point {
        self.second.map_or(self.first, |second| second.centre)
    }

    /// The first ring's centre, where its hub stays under a second ring.
    pub(crate) fn first_centre(&self) -> Point {
        self.first
    }

    /// The first ring's slot whose second ring is open.
    pub(crate) fn parent(&self) -> Option<usize> {
        self.second.map(|second| second.parent)
    }

    /// The cells of the ring in use. In a second ring the first cell is Back.
    pub(crate) fn layout(&self) -> Layout {
        self.form.layout(self.parent(), self.count(), self.from())
    }

    pub(crate) fn aim(&self) -> Option<Aim> {
        self.aim
    }

    pub(crate) fn focus(&self) -> Option<usize> {
        self.focus
    }

    /// Whether the number chips are drawn. A digit picks only while they are.
    pub(crate) fn shows_numbers(&self) -> bool {
        self.numbers
    }

    // =====================
    //  The ring in use.
    // =====================

    fn leaves(&self, parent: usize) -> &[Leaf] {
        match self.slots.get(parent) {
            Some(Slot::Second(leaves)) => leaves,
            _ => &[],
        }
    }

    fn count(&self) -> usize {
        self.second.map_or(self.slots.len(), |second| self.leaves(second.parent).len() + 1)
    }

    fn from(&self) -> f64 {
        self.second.map_or(self.first_from, |second| second.from)
    }

    fn kind(&self, index: usize) -> Kind {
        match self.second {
            Some(_) if index == 0 => Kind::Back,
            Some(second) => self.leaves(second.parent).get(index - 1).map_or(Kind::Empty, |&leaf| leaf.into()),
            None => match self.slots.get(index) {
                Some(Slot::Leaf(leaf)) => (*leaf).into(),
                Some(Slot::Second(_)) => Kind::Opens,
                None => Kind::Empty,
            },
        }
    }

    fn units(&self) -> f64 {
        self.screen.scale * self.size
    }

    /// The aim of a pointer position, none on an empty slot. A plate under the
    /// pointer comes before its direction.
    fn aim_at(&self, point: Point) -> Option<Aim> {
        let dead = HUB_RADIUS * self.units();
        let aimed = match self.plate_under(point) {
            Some(index) => Aim::Slot(index),
            None => aim(self.centre(), point + self.offset, self.count(), self.from(), dead),
        };
        match aimed {
            Aim::Slot(index) if self.kind(index) == Kind::Empty => None,
            aimed => Some(aimed),
        }
    }

    /// The signpost under the pointer: a wide plate's end lies in its
    /// neighbour's direction.
    fn plate_under(&self, point: Point) -> Option<usize> {
        if self.form == Form::Comb {
            return None;
        }
        let (from, units) = (point + self.offset - self.centre(), self.units());
        self.layout().plate_at(Point::new(from.x / units, from.y / units))
    }

    /// Whether `point` is pushed past the ring: far enough from its centre,
    /// and past every signpost that way.
    fn pushes(&self, point: Point) -> bool {
        let (centre, at) = (self.centre(), point + self.offset);
        let away = centre.distance_to(at) / self.units();
        away > PUSH_DISTANCE && (self.form == Form::Comb || away > self.layout().reach(centre.angle_to(at)))
    }
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::super::geometry::Rect;
    use super::*;

    const READY: Slot = Slot::Leaf(Leaf::Ready);
    const PRESS: Point = Point::new(1000.0, 700.0);

    fn screen() -> Screen {
        Screen { bounds: Rect { left: 0.0, top: 0.0, right: 2560.0, bottom: 1440.0 }, scale: 1.0 }
    }

    /// Eight slots: a second ring first, an empty one, an unavailable one.
    fn slots() -> Vec<Slot> {
        let second = Slot::Second(vec![Leaf::Ready, Leaf::Empty, Leaf::Off, Leaf::Ready]);
        let mut slots = vec![READY; 8];
        slots[0] = second;
        slots[3] = Slot::Leaf(Leaf::Empty);
        slots[5] = Slot::Leaf(Leaf::Off);
        slots
    }

    fn open_at(slots: Vec<Slot>, pointer: Point) -> (Session, Point) {
        Session::open(slots, Form::Comb, 0.0, screen(), 1.0, ms(1000), pointer)
    }

    fn open() -> Session {
        open_at(slots(), PRESS).0
    }

    /// A session left open by a tap.
    fn tapped() -> Session {
        let mut session = open();
        assert_eq!(session.handle(ms(1100), Event::Release(PRESS)), Answer::Redraw);
        session
    }

    fn ms(value: u64) -> Duration {
        Duration::from_millis(value)
    }

    /// The pointer `radius` from the current centre towards slot `index`.
    fn towards(session: &Session, index: usize, radius: f64) -> Point {
        session.centre() + Point::polar(session.layout().cells[index].angle, radius)
    }

    fn send(session: &mut Session, event: Event) -> Answer {
        session.handle(ms(5000), event)
    }

    fn run(slot: usize, inner: Option<usize>) -> Answer {
        Answer::Run(Choice { slot, inner })
    }

    #[test]
    fn a_tap_is_under_220_ms_and_under_the_hub_radius_of_movement() {
        let mut session = open();
        assert_eq!(session.handle(ms(1219), Event::Release(PRESS + Point::new(33.0, 0.0))), Answer::Redraw);
        assert_eq!((session.focus(), session.shows_numbers()), (Some(0), true), "the top item, and the numbers");
        assert_eq!(session.aim(), None);

        let mut session = open();
        assert_eq!(session.handle(ms(1220), Event::Release(PRESS)), Answer::Close);

        let mut session = open();
        assert_eq!(session.handle(ms(1100), Event::Release(PRESS + Point::new(34.0, 0.0))), run(2, None));
    }

    #[test]
    fn a_flick_released_before_any_move_runs_the_slot() {
        let mut session = open();
        assert_eq!(session.handle(ms(1050), Event::Release(PRESS + Point::new(400.0, 0.0))), run(2, None));
        assert_eq!(send(&mut session, Event::Press), Answer::Nothing);
    }

    #[test]
    fn a_hold_aims_as_it_moves_and_runs_on_release() {
        let mut session = open();
        let at = towards(&session, 1, 90.0);
        assert_eq!(send(&mut session, Event::Move(at)), Answer::Redraw);
        assert_eq!(session.aim(), Some(Aim::Slot(1)));
        assert_eq!(send(&mut session, Event::Move(at + Point::new(1.0, 0.0))), Answer::Nothing);
        assert_eq!(send(&mut session, Event::Release(at)), run(1, None));
    }

    #[test]
    fn empty_and_unavailable_slots_run_nothing() {
        let mut session = open();
        let empty = towards(&session, 3, 90.0);
        send(&mut session, Event::Move(empty));
        assert_eq!(session.aim(), None);
        assert_eq!(send(&mut session, Event::Release(empty)), Answer::Close);

        let mut session = open();
        let off = towards(&session, 5, 90.0);
        send(&mut session, Event::Move(off));
        assert_eq!(session.aim(), Some(Aim::Slot(5)));
        assert_eq!(send(&mut session, Event::Release(off)), Answer::Close);

        let mut session = tapped();
        for index in [3, 5] {
            let at = towards(&session, index, 90.0);
            assert_eq!(send(&mut session, Event::Click(at)), Answer::Redraw);
        }
    }

    #[test]
    fn a_tapped_ring_takes_clicks_and_ignores_later_releases() {
        let mut session = tapped();
        assert_eq!(send(&mut session, Event::Release(PRESS + Point::new(200.0, 0.0))), Answer::Nothing);
        let at = towards(&session, 6, 90.0);
        assert_eq!(send(&mut session, Event::Click(at)), run(6, None));

        let mut session = tapped();
        let hub = session.centre();
        assert_eq!(send(&mut session, Event::Click(hub)), Answer::Close);
    }

    #[test]
    fn everything_else_closes_the_ring() {
        for event in [Event::Press, Event::Dismiss, Event::Key(Key::Other), Event::Key(Key::Escape), Event::Key(Key::Backspace)] {
            assert_eq!(send(&mut tapped(), event), Answer::Close, "{event:?}");
        }
        assert_eq!(send(&mut tapped(), Event::Leave), Answer::Close);
    }

    #[test]
    fn a_hold_that_leaves_keeps_its_lit_aim() {
        let mut session = open();
        let at = towards(&session, 2, 90.0);
        send(&mut session, Event::Move(at));
        assert_eq!(send(&mut session, Event::Leave), Answer::Nothing);
        assert_eq!(send(&mut session, Event::Release(Point::new(-300.0, 700.0))), run(2, None));
    }

    #[test]
    fn a_release_off_the_screen_closes_though_the_keys_had_the_focus() {
        let away = Point::new(-300.0, 700.0);
        for leaves in [true, false] {
            let mut session = open();
            send(&mut session, Event::Key(Key::Right));
            if leaves {
                send(&mut session, Event::Leave);
            }
            assert_eq!(send(&mut session, Event::Release(away)), Answer::Close, "told it left: {leaves}");
        }
        // Even one that reads as a tap, the pointer move having been refused.
        let (mut session, shift) = open_at(slots(), Point::new(1.0, 700.0));
        session.move_refused(shift);
        assert_ne!(session.handle(ms(1100), Event::Release(Point::new(-1.0, 700.0))), Answer::Redraw);
    }

    #[test]
    fn a_hold_that_leaves_with_nothing_lit_is_decided_by_the_release_point() {
        let left_of = |session: &Session| Point::new(-300.0, session.centre().y);
        let mut session = open();
        assert_eq!(send(&mut session, Event::Leave), Answer::Nothing);
        let release = left_of(&session);
        assert_eq!(send(&mut session, Event::Release(release)), run(6, None));

        // An unavailable item is not lit.
        let mut session = open();
        let off = towards(&session, 5, 90.0);
        send(&mut session, Event::Move(off));
        send(&mut session, Event::Leave);
        let release = left_of(&session);
        assert_eq!(send(&mut session, Event::Release(release)), run(6, None));
    }

    #[test]
    fn a_ring_is_never_opened_off_its_screen() {
        let mut session = open();
        let at = towards(&session, 0, 90.0);
        send(&mut session, Event::Move(at));
        send(&mut session, Event::Leave);
        assert_eq!(send(&mut session, Event::Release(Point::new(1000.0, -200.0))), Answer::Close);
    }

    #[test]
    fn a_ring_moved_in_from_an_edge_takes_the_pointer_with_it() {
        let press = Point::new(5.0, 6.0);
        let (mut session, shift) = open_at(slots(), press);
        assert_eq!(press + shift, session.centre());
        assert!(shift.x > 0.0 && shift.y > 0.0);
        // The move made onto the ring is not one by hand.
        assert_eq!(send(&mut session, Event::Move(press + shift)), Answer::Nothing);
        assert_eq!(session.handle(ms(1100), Event::Release(press + shift)), Answer::Redraw);
        assert_eq!(send(&mut session, Event::Move(press + shift)), Answer::Nothing);
        assert!(session.shows_numbers());
    }

    #[test]
    fn a_refused_pointer_move_shifts_the_aim() {
        let press = Point::new(5.0, 6.0);
        let (mut session, shift) = open_at(slots(), press);
        session.move_refused(shift);
        assert_eq!(send(&mut session, Event::Move(press)), Answer::Nothing);
        assert_eq!(session.handle(ms(1100), Event::Release(press)), Answer::Redraw);

        let (mut session, shift) = open_at(slots(), press);
        session.move_refused(shift);
        let right = press + Point::new(90.0, 0.0);
        send(&mut session, Event::Move(right));
        assert_eq!(session.aim(), Some(Aim::Slot(2)));
        assert_eq!(send(&mut session, Event::Release(right)), run(2, None));
    }

    #[test]
    fn pushing_to_190_opens_a_second_ring_and_back_returns() {
        let mut session = open();
        let first = session.centre();
        let near = towards(&session, 0, 190.0);
        assert_eq!(send(&mut session, Event::Move(near)), Answer::Redraw);
        assert_eq!(session.parent(), None);

        let far = towards(&session, 0, 191.0);
        let Answer::Moved(shift) = send(&mut session, Event::Move(far)) else { panic!("no second ring") };
        assert_eq!(far + shift, session.centre());
        assert_eq!((session.parent(), session.first_centre()), (Some(0), first));
        assert_eq!(session.layout().cells.len(), 5);
        // Back is the first slot, on the side of the first ring.
        assert!((session.layout().cells[0].angle - 180.0).abs() < 1.0);
        assert_eq!((session.focus(), session.shows_numbers()), (None, false));

        // Pushing anywhere but on Back stays.
        let out = towards(&session, 1, 400.0);
        send(&mut session, Event::Move(out));
        assert_eq!(session.parent(), Some(0));

        let back = towards(&session, 0, 191.0);
        let Answer::Moved(shift) = send(&mut session, Event::Move(back)) else { panic!("no way back") };
        assert_eq!((session.parent(), back + shift), (None, first));
    }

    #[test]
    fn a_release_in_a_second_ring_names_both_slots() {
        let mut session = open();
        let far = towards(&session, 0, 200.0);
        send(&mut session, Event::Move(far));
        let at = towards(&session, 4, 90.0);
        assert_eq!(session.handle(ms(6000), Event::Release(at)), run(0, Some(3)));
    }

    #[test]
    fn releasing_or_clicking_on_a_parent_or_back_changes_ring() {
        let mut session = open();
        let at = towards(&session, 0, 90.0);
        assert!(matches!(send(&mut session, Event::Release(at)), Answer::Moved(_)));
        assert_eq!(session.parent(), Some(0));
        let back = towards(&session, 0, 90.0);
        assert!(matches!(send(&mut session, Event::Click(back)), Answer::Moved(_)));
        assert_eq!(session.parent(), None);
        let at = towards(&session, 0, 90.0);
        assert!(matches!(send(&mut session, Event::Click(at)), Answer::Moved(_)));
        // The hub closes the whole ring.
        let hub = session.centre();
        assert_eq!(send(&mut session, Event::Click(hub)), Answer::Close);
    }

    #[test]
    fn a_second_ring_from_the_top_edge_stays_on_screen() {
        let (mut session, _) = open_at(slots(), Point::new(3.0, 3.0));
        let at = towards(&session, 0, 90.0);
        send(&mut session, Event::Click(at));
        let extent = session.layout().extent();
        let centre = session.centre();
        assert!(centre.x + extent.left >= 8.0 && centre.y + extent.top >= 8.0);
    }

    #[test]
    fn keys_step_past_empty_slots_both_ways() {
        let mut session = tapped();
        for (key, focus) in [(Key::Left, 7), (Key::Up, 6), (Key::Right, 7), (Key::Down, 0), (Key::Right, 1), (Key::Right, 2), (Key::Right, 4)] {
            assert_eq!(send(&mut session, Event::Key(key)), Answer::Redraw);
            assert_eq!(session.focus(), Some(focus), "{key:?}");
        }
        assert_eq!(send(&mut session, Event::Key(Key::Enter)), run(4, None));
    }

    #[test]
    fn numbers_run_their_slot_in_both_rings() {
        assert_eq!(send(&mut tapped(), Event::Key(Key::Digit(8))), run(7, None));
        let mut session = tapped();
        // Empty, unavailable and absent slots.
        for number in [0, 4, 6, 9] {
            assert_eq!(send(&mut session, Event::Key(Key::Digit(number))), Answer::Nothing, "{number}");
        }
        assert!(matches!(send(&mut session, Event::Key(Key::Digit(1))), Answer::Moved(_)));
        assert_eq!((session.parent(), session.focus(), session.shows_numbers()), (Some(0), Some(1), true));
        assert_eq!(send(&mut session, Event::Key(Key::Digit(5))), run(0, Some(3)));
    }

    #[test]
    fn a_number_that_is_not_drawn_picks_nothing() {
        // While held, before any key.
        let mut session = open();
        assert!(!session.shows_numbers());
        assert_eq!(send(&mut session, Event::Key(Key::Digit(2))), Answer::Nothing);
        send(&mut session, Event::Key(Key::Right));
        assert_eq!(send(&mut session, Event::Key(Key::Digit(2))), run(1, None), "an arrow drew them");

        // Once the mouse took over, in either ring.
        let mut session = tapped();
        for parent in [None, Some(0)] {
            assert_eq!(session.parent(), parent);
            let aside = session.centre() + Point::new(10.0, 0.0);
            send(&mut session, Event::Move(aside));
            assert!(!session.shows_numbers());
            assert_eq!(send(&mut session, Event::Key(Key::Digit(2))), Answer::Nothing);
            if parent.is_none() {
                send(&mut session, Event::Key(Key::Down));
                send(&mut session, Event::Key(Key::Digit(1)));
            }
        }
        // A second ring the pointer opened draws none either.
        let mut session = tapped();
        let at = towards(&session, 0, 90.0);
        send(&mut session, Event::Click(at));
        assert_eq!((session.parent(), session.shows_numbers()), (Some(0), false));
        assert_eq!(send(&mut session, Event::Key(Key::Digit(2))), Answer::Nothing);
    }

    #[test]
    fn a_ring_no_key_is_heard_for_draws_nothing_for_them() {
        let mut session = tapped();
        assert!(session.drop_keys());
        assert_eq!((session.focus(), session.shows_numbers()), (None, false));
        assert!(!session.drop_keys());
    }

    #[test]
    fn what_runs_shows_lit_and_no_longer_focused() {
        let mut session = tapped();
        send(&mut session, Event::Key(Key::Digit(3)));
        assert_eq!((session.aim(), session.focus()), (Some(Aim::Slot(2)), None));
    }

    /// The ring held in, pushed past its first slot at 5000 ms, and how far out.
    fn pushed(radius: f64) -> (Session, Point) {
        let mut session = open();
        let far = towards(&session, 0, 191.0);
        assert!(matches!(send(&mut session, Event::Move(far)), Answer::Moved(_)));
        let end = session.first_centre() + Point::polar(0.0, radius);
        send(&mut session, Event::Move(end));
        (session, end)
    }

    #[test]
    fn a_release_just_after_a_push_leaves_the_second_ring_open_wherever_it_is() {
        for radius in [195.0, 210.0, 260.0, 500.0, 900.0] {
            for after in [0, 100, 250] {
                let (mut session, end) = pushed(radius);
                assert_eq!(session.handle(ms(5000 + after), Event::Release(end)), Answer::Redraw, "{radius} {after}");
                assert_eq!(session.parent(), Some(0));
                // It is open for a click.
                let at = towards(&session, 1, 90.0);
                assert_eq!(session.handle(ms(6000), Event::Click(at)), run(0, Some(0)));
            }
        }
        // Heard before the push was seen.
        let (mut session, end) = pushed(300.0);
        assert_eq!(session.handle(ms(4990), Event::Release(end)), Answer::Redraw);
        // Off the screen, told of the pointer leaving before or after.
        for told_first in [true, false] {
            let (mut session, end) = pushed(900.0);
            if told_first {
                send(&mut session, Event::Leave);
            }
            assert_eq!(session.handle(ms(5100), Event::Release(end)), Answer::Redraw);
            if !told_first {
                assert_eq!(session.handle(ms(5110), Event::Leave), Answer::Nothing);
            }
            // Back on it, leaving again closes as after a tap.
            let inside = session.centre() + Point::new(20.0, 0.0);
            session.handle(ms(5500), Event::Move(inside));
            assert_eq!(session.handle(ms(5600), Event::Leave), Answer::Close);
        }
    }

    #[test]
    fn a_later_release_after_a_push_picks_and_so_does_one_after_no_push() {
        let (mut session, end) = pushed(200.0);
        assert_eq!(session.handle(ms(5251), Event::Release(end)), Answer::Close, "on the hub");
        let (mut session, _) = pushed(200.0);
        let at = towards(&session, 1, 90.0);
        send(&mut session, Event::Move(at));
        assert_eq!(session.handle(ms(5251), Event::Release(at)), run(0, Some(0)));
        // Back on the first ring the push no longer counts.
        let (mut session, _) = pushed(200.0);
        let back = towards(&session, 0, 191.0);
        send(&mut session, Event::Move(back));
        let at = towards(&session, 1, 90.0);
        assert_eq!(session.handle(ms(5100), Event::Release(at)), run(1, None));
    }

    #[test]
    fn a_shortcut_nobody_hears_come_up_leaves_either_ring_open_and_picks_nothing() {
        for keys in [true, false] {
            for in_second in [true, false] {
                for (lit, left) in [(false, false), (true, false), (true, true), (false, true)] {
                    let mut session = if in_second { pushed(191.0).0 } else { open() };
                    if lit {
                        let at = towards(&session, 1, 90.0);
                        send(&mut session, Event::Move(at));
                    }
                    if left {
                        send(&mut session, Event::Leave);
                    }
                    let parent = session.parent();
                    assert_eq!(session.stand_open(keys), Answer::Redraw);
                    assert_eq!((session.parent(), session.shows_numbers(), session.focus().is_some()), (parent, keys, keys));
                    assert_eq!(session.handle(ms(9000), Event::Release(PRESS)), Answer::Nothing, "no longer held");
                    assert_eq!(session.stand_open(keys), Answer::Nothing);
                    let at = towards(&session, 1, 90.0);
                    let slot = if in_second { run(0, Some(0)) } else { run(1, None) };
                    assert_eq!(send(&mut session, Event::Click(at)), slot);
                    assert_eq!(session.stand_open(keys), Answer::Nothing, "it is over");
                }
            }
        }
    }

    #[test]
    fn a_nudge_leaves_the_focus_and_slow_travel_adds_up() {
        let mut session = tapped();
        for x in 1..=6 {
            assert_eq!(send(&mut session, Event::Move(PRESS + Point::new(f64::from(x), 0.0))), Answer::Nothing);
        }
        assert_eq!((session.focus(), session.shows_numbers()), (Some(0), true));
        // An arrow does not start the measure again.
        send(&mut session, Event::Key(Key::Right));
        assert_eq!(send(&mut session, Event::Move(PRESS + Point::new(7.0, 0.0))), Answer::Redraw);
        assert_eq!((session.focus(), session.shows_numbers()), (None, false));

        // On a denser screen it is as far to the hand.
        let dense = Screen { scale: 2.0, ..screen() };
        let (mut session, _) = Session::open(slots(), Form::Comb, 0.0, dense, 0.85, ms(0), PRESS);
        send(&mut session, Event::Key(Key::Right));
        assert_eq!(send(&mut session, Event::Move(PRESS + Point::new(12.0, 0.0))), Answer::Nothing);
        assert_eq!(send(&mut session, Event::Move(PRESS + Point::new(13.0, 0.0))), Answer::Redraw);
    }

    #[test]
    fn a_nudge_leaves_the_focus_in_a_ring_the_keys_turned_to_and_in_a_held_one() {
        for refused in [false, true] {
            let mut session = tapped();
            let Answer::Moved(shift) = send(&mut session, Event::Key(Key::Enter)) else { panic!("no second ring") };
            let mut pointer = PRESS + shift;
            if refused {
                session.move_refused(shift);
                pointer = PRESS;
            }
            assert_eq!(send(&mut session, Event::Move(pointer + Point::new(1.0, 1.0))), Answer::Nothing);
            assert_eq!(session.focus(), Some(1));
            assert_eq!(send(&mut session, Event::Move(pointer + Point::new(5.0, 5.0))), Answer::Redraw);
        }
        let mut session = open();
        send(&mut session, Event::Key(Key::Right));
        let nudged = PRESS + Point::new(3.0, 0.0);
        send(&mut session, Event::Move(nudged));
        assert_eq!(send(&mut session, Event::Release(nudged)), Answer::Redraw, "it stays open");
        assert_eq!(session.focus(), Some(0));
    }

    #[test]
    fn the_second_click_of_a_double_click_does_nothing_after_a_ring_change() {
        let mut session = tapped();
        let at = towards(&session, 0, 90.0);
        assert!(matches!(send(&mut session, Event::Click(at)), Answer::Moved(_)));
        let hub = session.centre();
        assert_eq!(send(&mut session, Event::SecondClick(hub)), Answer::Nothing);
        assert_eq!(session.parent(), Some(0));
        let back = towards(&session, 0, 90.0);
        assert!(matches!(send(&mut session, Event::Click(back)), Answer::Moved(_)));
        let hub = session.centre();
        assert_eq!(send(&mut session, Event::SecondClick(hub)), Answer::Nothing);
        assert_eq!(session.parent(), None);
        // One alone, or after a click that changed nothing, is a click.
        assert_eq!(send(&mut session, Event::Click(hub)), Answer::Close);
        let mut session = tapped();
        let empty = towards(&session, 3, 90.0);
        send(&mut session, Event::Click(empty));
        let at = towards(&session, 1, 90.0);
        assert_eq!(send(&mut session, Event::SecondClick(at)), run(1, None));
    }

    #[test]
    fn with_no_room_on_any_side_a_second_ring_by_keys_stands_as_far_as_it_can() {
        let bounds = Rect { left: 0.0, top: 0.0, right: 1024.0, bottom: 768.0 };
        let screen = Screen { bounds, scale: 1.5 };
        let mut least = f64::MAX;
        for x in (0..1024).step_by(31) {
            for y in (0..768).step_by(31) {
                let mut slots = vec![READY; 8];
                slots[0] = Slot::Second(vec![Leaf::Ready; 7]);
                let pointer = Point::new(f64::from(x), f64::from(y));
                let mut session = Session::open(slots, Form::Comb, 0.0, screen, 1.0, ms(0), pointer).0;
                let first = session.centre();
                session.stand_open(true);
                send(&mut session, Event::Key(Key::Digit(1)));
                let centre = session.centre();
                let apart = centre.distance_to(first) / 1.5;
                least = least.min(apart);
                // Whole on the screen, and as far as the longer axis allows.
                let extent = session.layout().extent();
                assert!(centre.x + extent.left * 1.5 >= 11.0 && centre.x + extent.right * 1.5 <= 1013.0, "{x} {y}");
                assert!(centre.y + extent.top * 1.5 >= 11.0 && centre.y + extent.bottom * 1.5 <= 757.0, "{x} {y}");
                let room = (first.x - 282.0).max(1024.0 - 282.0 - first.x) / 1.5;
                assert!(apart >= room.min(220.0) - 6.0, "{x} {y}: {apart} of {room}");
            }
        }
        assert!(least > 145.0, "never on the first ring: {least}");
    }

    /// A second ring of `items` in slot 1 of a full ring, opened by its number
    /// on a screen of the common size, at `scale`.
    fn second_by_key(items: usize, pointer: Point, scale: f64) -> (Session, Point) {
        let mut slots = vec![READY; 8];
        slots[0] = Slot::Second(vec![Leaf::Ready; items]);
        let bounds = Rect { left: 0.0, top: 0.0, right: 1920.0, bottom: 1080.0 };
        let mut session = Session::open(slots, Form::Comb, 0.0, Screen { bounds, scale }, 1.0, ms(0), pointer).0;
        send(&mut session, Event::Key(Key::Down));
        let first = session.centre();
        assert!(matches!(send(&mut session, Event::Key(Key::Digit(1))), Answer::Moved(_)));
        (session, first)
    }

    #[test]
    fn a_second_ring_opened_by_keys_leaves_the_first_hub_clear_wherever_the_ring_is() {
        for scale in [1.0, 1.25, 1.5] {
            for items in 0..=7 {
                for (x, y) in [(960.0, 540.0), (0.0, 0.0), (960.0, 0.0), (1919.0, 0.0), (1919.0, 540.0), (1919.0, 1079.0), (0.0, 1079.0)] {
                    let (session, first) = second_by_key(items, Point::new(x, y), scale);
                    for cell in session.layout().cells {
                        let centre = session.centre() + Point::new(cell.centre.x * scale, cell.centre.y * scale);
                        let gap = centre.distance_to(first) / scale - 49.0 - HUB_RADIUS;
                        assert!(gap >= 0.0, "{items} items from {x} {y} at {scale}: {gap}");
                    }
                    let back = session.layout().cells[0].angle;
                    let turn = (back - session.centre().angle_to(first)).abs();
                    assert!(turn < 0.5 || turn > 359.5, "Back faces the first ring");
                }
            }
        }
        let (session, first) = second_by_key(7, Point::new(960.0, 540.0), 1.0);
        let above = first - session.centre();
        assert!(above.x.abs() < 1.0 && above.y > 190.0, "straight above, further than a push");
    }

    #[test]
    fn a_second_ring_opened_by_keys_sits_above_and_escape_goes_up_one() {
        let mut session = tapped();
        let first = session.centre();
        let Answer::Moved(shift) = send(&mut session, Event::Key(Key::Enter)) else { panic!("no second ring") };
        assert_eq!(shift, Point::new(0.0, -190.0));
        assert_eq!(session.centre(), first + shift);
        send(&mut session, Event::Key(Key::Left));
        assert_eq!(session.focus(), Some(0));
        assert_eq!(send(&mut session, Event::Key(Key::Enter)), Answer::Moved(Point::new(0.0, 190.0)));
        send(&mut session, Event::Key(Key::Digit(1)));
        assert_eq!(send(&mut session, Event::Key(Key::Backspace)), Answer::Moved(Point::new(0.0, 190.0)));
        assert_eq!((session.parent(), session.focus(), session.shows_numbers()), (None, Some(0), true), "on the item it left");
        assert_eq!(send(&mut session, Event::Key(Key::Escape)), Answer::Close);
    }

    #[test]
    fn the_mouse_takes_over_from_the_keys() {
        let mut session = tapped();
        send(&mut session, Event::Key(Key::Down));
        let at = session.centre() + Point::new(10.0, 0.0);
        assert_eq!(send(&mut session, Event::Move(at)), Answer::Redraw);
        assert_eq!((session.focus(), session.shows_numbers(), session.aim()), (None, false, Some(Aim::Hub)));
        assert_eq!(send(&mut session, Event::Key(Key::Enter)), Answer::Nothing, "nothing has the focus");
        // And the keys from the mouse.
        assert_eq!(send(&mut session, Event::Key(Key::Down)), Answer::Redraw);
        assert_eq!((session.focus(), session.shows_numbers(), session.aim()), (Some(0), true, None));
    }

    #[test]
    fn keys_used_during_a_hold_leave_the_ring_open() {
        let mut session = open();
        send(&mut session, Event::Key(Key::Right));
        assert_eq!(send(&mut session, Event::Release(PRESS)), Answer::Redraw);
        assert_eq!(send(&mut session, Event::Key(Key::Enter)), Answer::Moved(Point::new(0.0, -190.0)));
    }

    #[test]
    fn the_distances_follow_the_screen_and_the_ring_size() {
        let screen = Screen { scale: 2.0, ..screen() };
        let (mut session, _) = Session::open(slots(), Form::Comb, 0.0, screen, 0.5, ms(0), PRESS);
        let near = towards(&session, 0, 190.0);
        send(&mut session, Event::Move(near));
        assert_eq!(session.parent(), None);
        let far = towards(&session, 0, 191.0);
        assert!(matches!(send(&mut session, Event::Move(far)), Answer::Moved(_)));
    }

    #[test]
    fn a_ring_started_at_an_angle_aims_from_it() {
        let (mut session, _) = Session::open(vec![READY], Form::Comb, 90.0, screen(), 1.0, ms(0), PRESS);
        assert_eq!(session.layout().cells[0].angle, 90.0);
        let right = PRESS + Point::new(90.0, 0.0);
        assert_eq!(send(&mut session, Event::Release(right)), run(0, None));
    }

    #[test]
    fn a_refused_pointer_move_shifts_the_aim_in_a_second_ring_and_back() {
        let mut session = open();
        let far = towards(&session, 0, 200.0);
        let Answer::Moved(shift) = send(&mut session, Event::Move(far)) else { panic!("no second ring") };
        session.move_refused(shift);
        // The pointer stayed at `far`, which now stands for the second centre.
        assert_eq!(send(&mut session, Event::Move(far)), Answer::Nothing);
        let at = far + Point::polar(session.layout().cells[1].angle, 90.0);
        send(&mut session, Event::Move(at));
        assert_eq!(session.aim(), Some(Aim::Slot(1)));

        let back = far + Point::polar(session.layout().cells[0].angle, 200.0);
        let Answer::Moved(shift) = send(&mut session, Event::Move(back)) else { panic!("no way back") };
        session.move_refused(shift);
        assert_eq!(session.parent(), None);
        let at = back + Point::polar(90.0, 90.0);
        send(&mut session, Event::Move(at));
        // Right of the first centre, as far as the two refused moves shift it.
        assert_eq!(session.aim(), Some(Aim::Slot(2)));
        assert_eq!(send(&mut session, Event::Release(at)), run(2, None));
    }

    #[test]
    fn leaving_the_screen_from_a_second_ring() {
        let second = || {
            let mut session = open();
            let far = towards(&session, 0, 200.0);
            send(&mut session, Event::Move(far));
            session
        };
        // A lit item still runs.
        let mut session = second();
        let item = towards(&session, 1, 90.0);
        send(&mut session, Event::Move(item));
        assert_eq!(send(&mut session, Event::Leave), Answer::Nothing);
        assert_eq!(session.handle(ms(6000), Event::Release(Point::new(-300.0, 0.0))), run(0, Some(0)));

        // Back cannot be taken from off the screen.
        let mut session = second();
        let back = towards(&session, 0, 90.0);
        send(&mut session, Event::Move(back));
        send(&mut session, Event::Leave);
        assert_eq!(session.handle(ms(6000), Event::Release(Point::new(-300.0, 0.0))), Answer::Close);

        // With nothing lit the release point decides.
        let mut session = second();
        send(&mut session, Event::Leave);
        let release = session.centre() + Point::polar(session.layout().cells[4].angle, 3000.0);
        assert_eq!(session.handle(ms(6000), Event::Release(release)), run(0, Some(3)));

        // A tapped ring closes.
        let mut session = tapped();
        send(&mut session, Event::Key(Key::Enter));
        assert_eq!(session.parent(), Some(0));
        assert_eq!(send(&mut session, Event::Leave), Answer::Close);
    }
}
