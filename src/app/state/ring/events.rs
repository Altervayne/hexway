//! An open ring's events, each handed to its steering and the answer carried
//! out, and its drawing.

// -- Std Imports --
use std::time::{Duration, Instant};

// -- Crate Imports --
use super::heard::in_order;
use super::open::Opener;
use super::pointer::pixels;
use crate::app::state::AppState;
use crate::platform::{
    MouseEvent, PhysicalSize, RingInput, WindowHandle, cursor_position, front_window, milliseconds_since_boot,
};
use crate::render::{Color, DpiScale, LogicalPoint, LogicalSize};
use crate::ring::{Answer, Choice, Point};
use crate::ui::{RingStage, RingView, draw_quick_ring};

/// What a session's answer asks of the open ring, faked in tests.
trait AnswerDesk {
    fn draw(&mut self);
    /// The ring in use changed and with it the centre: the pointer follows.
    fn jump(&mut self, shift: Point);
    /// Close the ring and run what was picked.
    fn run(&mut self, choice: Choice);
    fn close(&mut self);
}

/// Do what `answer` asks.
fn carry_out(desk: &mut impl AnswerDesk, answer: Answer) {
    match answer {
        Answer::Nothing => {}
        Answer::Redraw => desk.draw(),
        Answer::Moved(shift) => {
            desk.jump(shift);
            desk.draw();
        }
        Answer::Run(choice) => desk.run(choice),
        Answer::Close => desk.close(),
    }
}

impl AnswerDesk for AppState {
    fn draw(&mut self) {
        self.draw_ring();
    }

    fn jump(&mut self, shift: Point) {
        if let Some(ring) = &mut self.ring.open
            && ring.steering.takes_along(cursor_position())
        {
            ring.jump_pointer(pixels(shift));
        }
    }

    fn run(&mut self, choice: Choice) {
        self.pick_ring_item(choice);
    }

    fn close(&mut self) {
        self.close_ring();
    }
}

impl AppState {
    /// A hook heard something: the side button opens a ring or closes the one
    /// open, and the rest is the open ring's. A note left by a ring closed
    /// since is dropped.
    pub(in crate::app::state) fn on_ring_input(&mut self) {
        let keys = self.ring.keys.as_ref().map(|keys| keys.take()).unwrap_or_default();
        for heard in in_order(keys, self.ring.side_button.take()) {
            match heard.input {
                RingInput::ButtonDown(pointer) => {
                    self.ring_pressed((heard.at, pointer), Opener::SideButton);
                    continue;
                }
                RingInput::ClickDown(pointer) => {
                    self.ring_pressed((heard.at, pointer), Opener::Click);
                    continue;
                }
                RingInput::ButtonUnheard => self.ring.side_button.went_unheard(Instant::now()),
                _ => {}
            }
            let Some(ring) = &mut self.ring.open else {
                continue;
            };
            let answer = ring.steering.hear(heard, front_window());
            self.carry_out_ring(answer);
        }
    }

    /// A pointer event reached the ring's window.
    pub(in crate::app::state) fn on_ring_mouse(&mut self, event: MouseEvent) {
        if let Some(ring) = &mut self.ring.open {
            let answer = ring.steering.on_mouse(Duration::from_millis(milliseconds_since_boot()), event);
            self.carry_out_ring(answer);
        }
    }

    /// Another window may have come to the front.
    pub(in crate::app::state) fn ring_saw_foreground(&mut self) {
        if self.ring.open.as_ref().is_some_and(|ring| ring.steering.left_behind(front_window())) {
            self.close_ring();
        }
    }

    /// `window` was given a size or a scale: whether it is the ring's. The
    /// ring closes when either is new, as it is laid out for the ones it
    /// opened at.
    pub(in crate::app::state) fn ring_resized(&mut self, window: WindowHandle, size: PhysicalSize, dpi: u32) -> bool {
        let Some(ring) = self.ring.open.as_ref().filter(|ring| ring.handle == window) else {
            return false;
        };
        let bounds = ring.steering.place.bounds;
        if (size.width as i32, size.height as i32, dpi) != (bounds.width(), bounds.height(), ring.dpi) {
            self.close_ring();
        }
        true
    }

    /// Do what the session answered.
    pub(super) fn carry_out_ring(&mut self, answer: Answer) {
        carry_out(self, answer);
    }

    /// Windows asked `window` to draw: whether it is the open ring's.
    pub(in crate::app::state) fn redraw_ring(&mut self, window: WindowHandle) -> bool {
        let owned = self.ring.owns(window);
        if owned {
            self.draw_ring();
        }
        owned
    }

    /// Draw the open ring as it stands. One that cannot be drawn closes, so
    /// no unseen window keeps the clicks.
    pub(in crate::app::state) fn draw_ring(&mut self) {
        let (palette, style) = (self.settings.palette, self.settings.effective.look.bar_style);
        let catalog = self.catalog();
        let Some(ring) = &mut self.ring.open else {
            return;
        };
        let steering = &ring.steering;
        let place = steering.place;
        let scale = DpiScale::from_dots_per_inch(ring.dpi);
        let centre = steering.centre_in_window();
        let stage = RingStage {
            centre: LogicalPoint { x: (centre.x / place.scale) as f32, y: (centre.y / place.scale) as f32 },
            size: place.size as f32,
            screen: LogicalSize {
                width: scale.physical_to_logical(place.bounds.width()),
                height: scale.physical_to_logical(place.bounds.height()),
            },
        };
        let layout = steering.layout();
        let view = RingView {
            faces: steering.shown_faces(),
            layout: &layout,
            aim: steering.aim(),
            focus: steering.focus(),
            numbers: steering.shows_numbers(),
            // The way back goes with the items that did not run.
            first: steering.first_hub().filter(|_| ring.subject.picked.is_none()),
            centre_words: steering.hub_words(),
            only: ring.subject.picked,
        };
        let drawn = ring.surface.draw(&self.render_device, Color::TRANSPARENT, |context| {
            draw_quick_ring(context, &palette, style, catalog, &view, stage)
        });
        if let Err(error) = drawn {
            self.close_ring();
            self.note_render_failure("the quick ring's frame failed", &error);
        }
    }
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::{AnswerDesk, carry_out};
    use crate::ring::{Answer, Choice, Point};

    #[derive(Default)]
    struct Desk(Vec<&'static str>);

    impl AnswerDesk for Desk {
        fn draw(&mut self) {
            self.0.push("draw");
        }

        fn jump(&mut self, _: Point) {
            self.0.push("jump");
        }

        fn run(&mut self, _: Choice) {
            self.0.push("run");
        }

        fn close(&mut self) {
            self.0.push("close");
        }
    }

    #[test]
    fn each_answer_is_carried_out() {
        for (answer, done) in [
            (Answer::Nothing, vec![]),
            (Answer::Redraw, vec!["draw"]),
            (Answer::Moved(Point::new(4.0, 0.0)), vec!["jump", "draw"]),
            (Answer::Run(Choice { slot: 2, inner: None }), vec!["run"]),
            (Answer::Close, vec!["close"]),
        ] {
            let mut desk = Desk::default();
            carry_out(&mut desk, answer);
            assert_eq!(desk.0, done, "{answer:?}");
        }
    }
}
