//! Which islands of a popped-out islands bar hide, and which a reveal brings
//! out, when they show one by one or one is kept out. Pure: islands come in
//! as their places, start to end.

/// Which of `count` islands hide: none of those `kept` out; while the bar
/// hides, every other one; while it shows, those not `out`, where `None` is
/// every island.
pub(super) fn hidden_islands(
    count: usize,
    shown: bool,
    out: Option<&[usize]>,
    kept: &[usize],
) -> Vec<usize> {
    (0..count)
        .filter(|island| !kept.contains(island))
        .filter(|island| !shown || out.is_some_and(|out| !out.contains(island)))
        .collect()
}

/// The islands out after a reveal at island `at` (`None`: every island):
/// with each island on its own, those out before and this one; otherwise
/// every one. `None` is every island.
pub(super) fn out_after_reveal(
    each: bool,
    shown: bool,
    out: Option<&[usize]>,
    at: Option<usize>,
) -> Option<Vec<usize>> {
    let island = at.filter(|_| each)?;
    match (shown, out) {
        (true, None) => None,
        (true, Some(out)) if out.contains(&island) => Some(out.to_vec()),
        (true, Some(out)) => Some(out.iter().copied().chain([island]).collect()),
        (false, _) => Some(vec![island]),
    }
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::{hidden_islands, out_after_reveal};

    #[test]
    fn kept_islands_never_hide_and_the_rest_follow_the_reveal() {
        assert_eq!(hidden_islands(3, false, None, &[2]), [0, 1]);
        assert!(hidden_islands(3, true, None, &[2]).is_empty());
        assert_eq!(hidden_islands(3, true, Some(&[0]), &[2]), [1]);
        assert_eq!(hidden_islands(3, true, Some(&[0]), &[]), [1, 2]);
    }

    #[test]
    fn each_on_its_own_brings_out_one_island_more_and_together_brings_all() {
        assert_eq!(out_after_reveal(true, false, None, Some(1)), Some(vec![1]));
        assert_eq!(
            out_after_reveal(true, true, Some(&[1]), Some(0)),
            Some(vec![1, 0])
        );
        assert_eq!(
            out_after_reveal(true, true, Some(&[1]), Some(1)),
            Some(vec![1])
        );
        assert_eq!(out_after_reveal(true, true, None, Some(1)), None);
        assert_eq!(out_after_reveal(true, false, None, None), None);
        assert_eq!(out_after_reveal(false, false, None, Some(1)), None);
    }
}
