//! What a dock that hides does next, pure, from what is true around it.

/// What is true around a dock.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(super) struct Around {
    /// Its place is taken: a window covers it, or it always hides.
    pub(super) covered: bool,
    /// Something opened from it, a file or a change waiting holds it out.
    pub(super) held: bool,
    pub(super) pointer_on: bool,
    /// A film or a game fills its screen.
    pub(super) aside: bool,
}

/// What asks.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Cause {
    /// A window just took its place, or a press or another window coming
    /// forward turned the person away from it.
    Sent,
    /// Anything else: the pointer left, a menu closed, a tool ended.
    Settled,
}

/// What the dock does.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Move {
    Stay,
    Show,
    /// Away at once.
    Leave,
    /// Away once the linger ends with nothing holding it.
    Linger,
}

/// The move of a dock that is `out` or away.
pub(super) fn next_move(out: bool, around: Around, cause: Cause) -> Move {
    match (out, around.covered) {
        (false, false) if !around.aside => Move::Show,
        (false, _) | (true, false) => Move::Stay,
        (true, true) if around.held || around.pointer_on => Move::Stay,
        (true, true) if cause == Cause::Sent => Move::Leave,
        (true, true) => Move::Linger,
    }
}

