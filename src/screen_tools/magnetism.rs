//! The rule Hexsnap and Hexspan share for edge snapping. Each keeps a
//! remembered mode, on by default, that its bar's magnet button and its
//! settings row both set; Ctrl held inverts it for the gesture under way and
//! never changes what is remembered. Every place a tool tests Ctrl to snap or
//! skip asks here, and the bars read it to show what a gesture will do.

/// Whether a gesture snaps, given the remembered mode and whether Ctrl is held.
pub(crate) fn effective_snapping(remembered: bool, control: bool) -> bool {
    remembered != control
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::effective_snapping;

    #[test]
    fn ctrl_inverts_the_remembered_mode_and_nothing_else_does() {
        assert!(effective_snapping(true, false), "on: snaps");
        assert!(!effective_snapping(true, true), "on, Ctrl: skips it once");
        assert!(!effective_snapping(false, false), "off: free");
        assert!(effective_snapping(false, true), "off, Ctrl: snaps once");
    }
}
