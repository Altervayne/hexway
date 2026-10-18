//! What Setup does to Start with Windows. A fresh install turns it on when
//! the person ticks the box, and takes away the value another copy turned
//! on when they untick it; an update points a value naming another copy at
//! the installed one, and leaves any other as it is.

/// What Start with Windows becomes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum SignIn {
    /// As it is.
    Leave,
    /// On, naming the installed program.
    Point,
    /// Off: the person unticked the value another copy had turned on.
    Remove,
}

/// What a run does to Start with Windows: `fresh` for a fresh install,
/// `run_value` when Start with Windows is on, `run_other` when it names
/// another copy, `ticked` for the first page's box.
pub(super) fn sign_in_for(fresh: bool, run_value: bool, run_other: bool, ticked: bool) -> SignIn {
    match (fresh, run_value, ticked) {
        (true, _, true) => SignIn::Point,
        (true, true, false) => SignIn::Remove,
        (false, true, _) if run_other => SignIn::Point,
        _ => SignIn::Leave,
    }
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::{SignIn, sign_in_for};

    #[test]
    fn a_fresh_install_follows_the_box_and_an_update_points_another_copy_s_value_here() {
        assert_eq!(sign_in_for(true, false, false, true), SignIn::Point, "ticked: on");
        assert_eq!(sign_in_for(true, true, true, false), SignIn::Remove, "unticked: another copy's value goes");
        assert_eq!(sign_in_for(true, false, false, false), SignIn::Leave, "unticked with none on: nothing");
        assert_eq!(sign_in_for(false, true, true, false), SignIn::Point, "an update: pointed here");
        assert_eq!(sign_in_for(false, true, false, false), SignIn::Leave, "an update naming this copy: as it is");
        assert_eq!(sign_in_for(false, false, false, true), SignIn::Leave, "an update with none on: as it is");
    }
}
