//! Files dragged over the notch, on a clock of the test's own: when it opens
//! to receive them, what a crossing and a leave make of it, and that it is
//! again what it was once they are gone.

// -- Std Imports --
use std::time::{Duration, Instant};

// -- Crate Imports --
use super::notch::{NotchFrame, ShelfNotch, Stage};
use super::open::ShelfContent;
use super::receive::{TEXT_ROOM, WORDS};
use super::slots::ShelfSlot;
use crate::locale::{Catalog, offered_languages};
use crate::render::theme::Palette;
use crate::render::{DpiScale, LogicalSize, MotionScale, RenderDevice};

const FRAME: NotchFrame<'static> = NotchFrame { palette: &Palette::CORRIDOR, glass: None, tint: &[] };

fn ms(count: u64) -> Duration {
    Duration::from_millis(count)
}

struct Desk {
    device: RenderDevice,
    notch: ShelfNotch,
    now: Instant,
}

impl Desk {
    fn new(motion: MotionScale) -> Desk {
        let mut notch = ShelfNotch::new(false, LogicalSize { width: 1024.0, height: 32.0 });
        notch.follow_motion(motion);
        Desk { device: RenderDevice::new().expect("a render device"), notch, now: Instant::now() }
    }

    fn drag(&mut self, over: bool) -> bool {
        self.notch.drag(over, (Catalog::english(), &self.device.text_core().measure_context()), self.now)
    }

    fn open(&mut self, files: usize) {
        let slot = ShelfSlot { name: "a.txt".to_owned(), detail: vec![String::new()], gone: false, away: false, folder: false, icon: None, thumbnail: None };
        let content = ShelfContent { slots: vec![slot; files], notice: None };
        self.notch.open(&content, (Catalog::english(), &self.device.text_core().measure_context()), self.now);
    }

    fn pass(&mut self, time: Duration) {
        self.now += time;
        self.notch.step(self.now);
    }

    fn settle(&mut self) {
        let from = self.now;
        while let Some(wait) = self.notch.wait(self.now, false) {
            self.pass(wait);
            assert!(self.now - from < ms(2000), "it never rests");
        }
    }

    fn foot(&self) -> f32 {
        self.notch.reach(DpiScale::from_dots_per_inch(96), &FRAME).iter().map(|part| part.bottom).fold(0.0, f32::max)
    }
}

#[test]
fn a_drag_that_rests_on_it_opens_it_to_receive_and_one_that_leaves_closes_it() {
    for motion in [MotionScale::Full, MotionScale::Reduced, MotionScale::Off] {
        let mut desk = Desk::new(motion);
        assert!(desk.drag(true) && !desk.drag(true), "crossing it asks once");
        desk.pass(ms(119));
        assert_eq!(desk.notch.stage, Stage::Rest);
        assert!(!desk.drag(true), "moving on does not start the rest again");
        desk.pass(ms(1));
        assert_eq!(desk.notch.stage, Stage::Receives { on_card: false });
        assert!(!desk.notch.is_open(), "there is no card to press or to take the front");
        desk.settle();
        assert_eq!(desk.notch.wait(desk.now, false), None, "{motion:?}: a drag that lies still costs nothing");
        assert!((155.0..158.0).contains(&desk.foot()), "{motion:?}: {}", desk.foot());
        assert!(desk.drag(false) && !desk.drag(false));
        desk.pass(ms(219));
        assert!(desk.drag(true), "back in time");
        desk.pass(ms(400));
        assert!(desk.notch.stage.receives());
        desk.drag(false);
        desk.settle();
        assert_eq!((desk.notch.stage, desk.foot()), (Stage::Rest, Desk::new(motion).foot()), "{motion:?}");
    }
}

#[test]
fn a_drag_that_only_crosses_opens_nothing() {
    let mut desk = Desk::new(MotionScale::Full);
    desk.drag(true);
    desk.pass(ms(60));
    desk.drag(false);
    desk.settle();
    assert_eq!((desk.notch.stage, desk.foot()), (Stage::Rest, Desk::new(MotionScale::Full).foot()));
}

#[test]
fn over_an_open_card_it_receives_and_the_card_is_back_once_the_drag_leaves_or_drops() {
    for drops in [false, true] {
        let mut desk = Desk::new(MotionScale::Off);
        desk.open(3);
        let open = desk.foot();
        desk.drag(true);
        desk.pass(ms(120));
        assert!(desk.notch.stage.receives() && desk.notch.is_open() && desk.notch.height.value < open - 50.0);
        assert_eq!(desk.foot(), open, "the drag stays on it where the card was");
        if drops {
            desk.notch.end_drag(desk.now);
        } else {
            desk.drag(false);
            desk.settle();
        }
        assert_eq!((desk.notch.stage, desk.foot()), (Stage::Open, open), "{drops}");
    }
}

#[test]
fn a_drop_ends_it_at_once_and_so_does_what_folds_it() {
    let mut desk = Desk::new(MotionScale::Off);
    desk.drag(true);
    desk.notch.end_drag(desk.now);
    desk.pass(ms(500));
    assert_eq!(desk.notch.stage, Stage::Rest, "a drop before it opened leaves nothing waiting");
    desk.drag(true);
    desk.pass(ms(120));
    desk.notch.end_drag(desk.now);
    desk.open(1);
    assert_eq!((desk.notch.stage, desk.notch.wait(desk.now, false)), (Stage::Open, None));
    desk.drag(true);
    desk.pass(ms(120));
    assert!(desk.notch.fold(desk.now) && !desk.notch.is_open());
    assert!(desk.notch.card.is_none() && desk.notch.wait(desk.now, false).is_none());
}

#[test]
fn the_tile_s_words_are_whole_in_every_language() {
    let device = RenderDevice::new().expect("a render device");
    let measure = device.text_core().measure_context();
    for language in offered_languages() {
        let mut notch = ShelfNotch::new(false, LogicalSize { width: 1024.0, height: 32.0 });
        notch.drag(true, (Catalog::bundled(language).expect("bundled"), &measure), Instant::now());
        let (first, second) = notch.tile.lines.clone();
        for line in [Some(first), second].into_iter().flatten() {
            assert!(!line.contains('\u{2026}') && measure.measure_text(&line, WORDS).width <= TEXT_ROOM, "{language:?}: {line}");
        }
    }
}
