//! The spring a size of the notch follows: quick, and a little past where it
//! goes before it settles there.

// -- Std Imports --
use std::time::Duration;

const PULL: f32 = 330.0;
const DRAG: f32 = 27.0;
/// The longest step it takes at once, and the most time a late frame counts.
const STEP: f32 = 0.008;
const LONGEST: f32 = 0.05;
/// How near and how slow counts as there.
const NEAR: f32 = 0.08;
const SLOW: f32 = 2.0;

#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Spring {
    pub(super) value: f32,
    pub(super) target: f32,
    speed: f32,
}

impl Spring {
    pub(super) const fn at(value: f32) -> Spring {
        Spring { value, target: value, speed: 0.0 }
    }

    pub(super) fn moves(&self) -> bool {
        self.value != self.target || self.speed != 0.0
    }

    /// The largest it gets if pulled back from here: its speed takes it no
    /// farther before the drag has stopped it.
    pub(super) fn farthest(&self) -> f32 {
        self.value + self.speed.max(0.0) / DRAG
    }

    pub(super) fn land(&mut self) {
        *self = Spring::at(self.target);
    }

    /// Move on by `time`.
    pub(super) fn step(&mut self, time: Duration) {
        let mut left = time.as_secs_f32().min(LONGEST);
        while left > 0.0 && self.moves() {
            let step = left.min(STEP);
            left -= step;
            self.speed += ((self.target - self.value) * PULL - self.speed * DRAG) * step;
            self.value += self.speed * step;
            if (self.target - self.value).abs() < NEAR && self.speed.abs() < SLOW {
                self.land();
            }
        }
    }
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::Spring;
    use std::time::Duration;

    #[test]
    fn it_settles_where_it_goes_within_half_a_second_a_little_past_it_first_at_any_rate() {
        for rate in [60, 144, 240] {
            let mut spring = Spring { target: 100.0, ..Spring::at(0.0) };
            let (mut most, mut frames) = (0.0_f32, 0);
            while spring.moves() {
                spring.step(Duration::from_secs(1) / rate);
                most = most.max(spring.value);
                frames += 1;
                assert!(frames < rate / 2 + rate / 10, "{rate} Hz");
            }
            assert_eq!(spring, Spring::at(100.0));
            assert!(most > 100.0 && most < 106.0, "{rate} Hz: {most}");
        }
    }
}
