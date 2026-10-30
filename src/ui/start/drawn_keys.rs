//! The keys an icon is drawn from. A window's icon asked for again after a
//! redraw has a new key; the revision before it, still on the device at the
//! size drawn, is drawn until the new image lands, so the icon never blinks.

// -- Crate Imports --
use super::icons::{IconOf, icon_key};

/// The keys an icon of `of` at `pixels` is drawn from, best first: its own,
/// then, for a window's icon with an earlier revision held at `pixels`, that
/// revision's.
pub(crate) fn drawn_keys(of: &IconOf, pixels: u32) -> impl Iterator<Item = u64> {
    let earlier = match of {
        IconOf::Window { bits, process_id, earlier, .. } => {
            let held = earlier.iter().find(|held| held.pixels == pixels);
            held.map(|held| IconOf::Window { bits: *bits, process_id: *process_id, revision: held.revision, earlier: Box::default() })
        }
        _ => None,
    };
    std::iter::once(icon_key(of, pixels)).chain(earlier.map(|earlier| icon_key(&earlier, pixels)))
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::{IconOf, drawn_keys, icon_key};
    use crate::ui::start::icons::HeldRevision;

    #[test]
    fn the_earlier_revision_is_drawn_until_the_new_one_lands_and_is_no_part_of_the_key() {
        let window = |revision, earlier: Vec<HeldRevision>| IconOf::Window { bits: 40, process_id: 7, revision, earlier: earlier.into() };
        let held = |pixels, revision| HeldRevision { pixels, revision };
        assert_eq!(icon_key(&window(4, vec![held(16, 3)]), 16), icon_key(&window(4, Vec::new()), 16), "the key is the revision's");
        assert_eq!(drawn_keys(&window(4, Vec::new()), 16).collect::<Vec<_>>(), [icon_key(&window(4, Vec::new()), 16)]);
        let both: Vec<u64> = drawn_keys(&window(4, vec![held(16, 3)]), 16).collect();
        assert_eq!(both, [icon_key(&window(4, Vec::new()), 16), icon_key(&window(3, Vec::new()), 16)], "its own first, then the earlier");
        assert_eq!(drawn_keys(&IconOf::App("x".to_owned()), 16).count(), 1);
    }

    #[test]
    fn the_earlier_revision_is_the_one_held_at_the_size_drawn() {
        let held = |pixels, revision| HeldRevision { pixels, revision };
        let of = IconOf::Window { bits: 40, process_id: 7, revision: 5, earlier: vec![held(16, 4), held(24, 3)].into() };
        let at = |revision| icon_key(&IconOf::Window { bits: 40, process_id: 7, revision, earlier: Box::default() }, 24);
        let keys: Vec<u64> = drawn_keys(&of, 24).collect();
        assert_eq!(keys, [at(5), at(3)], "the 24 pixel image of revision 3, not the 16 pixel one's revision");
        assert_eq!(drawn_keys(&of, 32).count(), 1, "nothing held at a size: its own key only");
    }
}
