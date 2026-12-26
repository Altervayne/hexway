//! What glass is worked out to, kept: the tints of the two materials with a
//! colour of their own once, and those of a lens, the palettes and the bars
//! while the last ones asked for are the same, since each redraw, and each
//! step of a slider, asks for the same ones many times.

// -- Std Imports --
use std::sync::{Mutex, OnceLock, PoisonError};

// -- Crate Imports --
use super::super::color_math::Rgb8;
use super::super::ground::Ground;
use super::solver::{GlassMaterial, GlassTints, lens, solved_tints};

/// The last answer found, and what for.
pub(super) struct Last<Asked, Answer>(Mutex<Option<(Asked, Answer)>>);

impl<Asked: Copy + PartialEq, Answer: Copy> Last<Asked, Answer> {
    pub(super) const fn new() -> Last<Asked, Answer> {
        Last(Mutex::new(None))
    }

    /// The answer for `asked`, solved when the last was for another.
    pub(super) fn of(&self, asked: Asked, solve: impl FnOnce() -> Answer) -> Answer {
        let kept = || self.0.lock().unwrap_or_else(PoisonError::into_inner);
        if let Some((last, answer)) = *kept()
            && last == asked
        {
            return answer;
        }
        let answer = solve();
        *kept() = Some((asked, answer));
        answer
    }
}

/// The place of `material` on `ground` among six, so no two of them take each
/// other's.
pub(super) fn place(material: GlassMaterial, ground: Ground) -> usize {
    let kind = match material {
        GlassMaterial::Frosted => 0,
        GlassMaterial::Smoked => 1,
        GlassMaterial::Lens(_) => 2,
    };
    2 * kind + usize::from(ground == Ground::Light)
}

/// The lens's tint and ink for a picked colour.
pub(super) fn kept_lens(picked: Rgb8) -> (Rgb8, Rgb8) {
    static LAST: Last<Rgb8, (Rgb8, Rgb8)> = Last::new();
    LAST.of(picked, || lens(picked))
}

/// The colour a lens picked as `picked` is drawn in.
pub fn glass_lens(picked: Rgb8) -> Rgb8 {
    kept_lens(picked).0
}

/// The tints and inks of `material` on `ground`.
pub fn glass_tints(material: GlassMaterial, ground: Ground) -> GlassTints {
    static NEUTRAL: [OnceLock<GlassTints>; 4] = [const { OnceLock::new() }; 4];
    static LENS: [Last<Rgb8, GlassTints>; 2] = [const { Last::new() }; 2];
    let solve = || solved_tints(material, ground);
    match material {
        GlassMaterial::Lens(picked) => LENS[place(material, ground) % 2].of(picked, solve),
        _ => *NEUTRAL[place(material, ground)].get_or_init(solve),
    }
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::{GlassMaterial, Ground, Last, Rgb8, glass_tints, kept_lens, lens, solved_tints};

    #[test]
    fn a_colour_is_solved_again_only_once_another_was_asked_for() {
        let (last, solves) = (Last::new(), std::cell::Cell::new(0));
        let ask = |red| {
            last.of(Rgb8::new(red, 0, 0), || {
                solves.set(solves.get() + 1);
                red
            })
        };
        assert_eq!([ask(1), ask(1), ask(2), ask(2), ask(1)], [1, 1, 2, 2, 1]);
        assert_eq!(solves.get(), 3);
    }

    #[test]
    fn a_kept_answer_is_the_one_the_solver_gives() {
        let picked = [Rgb8::new(0x15, 0x46, 0xFF), Rgb8::new(0x80, 0x80, 0x80), Rgb8::new(0x15, 0x46, 0xFF)];
        for picked in picked {
            assert_eq!(kept_lens(picked), lens(picked));
        }
        let lenses = picked.map(GlassMaterial::Lens);
        for material in [GlassMaterial::Frosted, GlassMaterial::Smoked].into_iter().chain(lenses) {
            for ground in [Ground::Dark, Ground::Light, Ground::Dark] {
                assert_eq!(glass_tints(material, ground), solved_tints(material, ground), "{material:?} {ground:?}");
            }
        }
    }
}
