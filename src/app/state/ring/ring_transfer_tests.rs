//! The trust an item keeps as it moves into a second ring and out of it.

// -- Crate Imports --
use super::ring_settings::edit_ring;
use super::ring_settings_tests::{Desk, RINGS, asking};
use crate::config::{RingContent, RingEdit, RingSpot, RingTarget, TileTarget, untrusted_ring_pick};

#[test]
fn an_item_keeps_its_trust_into_a_second_ring_and_out_and_gains_none() {
    let mut desk = Desk::new(RINGS);
    let add = RingEdit::Add {
        target: RingTarget::Tile(TileTarget::Path(r"C:\New\z.exe".to_owned())),
        label: String::new(),
        target_path: None,
    };
    edit_ring(&mut desk, None, add, None);
    let held = |desk: &Desk, parent: Option<&str>, path: &str| {
        let items = desk.store.ring().ring(parent).expect("a ring");
        let found = items.iter().find(|item| {
            matches!(&item.content, RingContent::Pick(pick) if pick.target == Some(RingTarget::Tile(TileTarget::Path(path.to_owned()))))
        });
        found.expect("held").id.clone()
    };
    for path in [r"C:\New\z.exe", r"C:\Imported\x.exe"] {
        let into = RingEdit::Transfer { id: held(&desk, None, path), to: Some("m".to_owned()), spot: RingSpot::Free };
        edit_ring(&mut desk, None, into, None);
    }
    let asks = |desk: &Desk| {
        let mut asks: Vec<String> = asking(&desk.store, &desk.trusted)
            .iter()
            .map(|section| {
                let (_, pick) = desk.store.ring().picks().find(|(record, _)| record == section).expect("held");
                pick.target.as_ref().map(RingTarget::to_text).unwrap_or_default()
            })
            .collect();
        asks.sort();
        asks
    };
    assert_eq!(asks(&desk), [r"path:C:\Hand\y.exe", r"path:C:\Imported\x.exe"]);
    let out = RingEdit::Transfer { id: held(&desk, Some("m"), r"C:\New\z.exe"), to: None, spot: RingSpot::Free };
    edit_ring(&mut desk, Some("m"), out, None);
    assert_eq!(asks(&desk), [r"path:C:\Hand\y.exe", r"path:C:\Imported\x.exe"]);
    let second = RingEdit::Transfer { id: "m".to_owned(), to: Some("m".to_owned()), spot: RingSpot::Free };
    let steps = desk.steps;
    edit_ring(&mut desk, None, second, None);
    assert_eq!(desk.steps, steps);
}

#[test]
fn what_run_once_allowed_moves_with_its_item_and_is_never_saved() {
    let mut desk = Desk::new(RINGS);
    let (record, print) = asked(&desk, "ring_item.i");
    desk.session.push((record, print));
    let into = RingEdit::Transfer { id: "i".to_owned(), to: Some("m".to_owned()), spot: RingSpot::Free };
    edit_ring(&mut desk, None, into, None);
    let inside = desk.session.last().expect("carried").0.clone();
    assert!(inside.starts_with("ring_inner.m."), "{:?}", desk.session);
    assert_eq!(asking(&desk.store, &desk.session), ["ring_inner.m.h"], "allowed for the session where it is now");
    let id = inside.rsplit('.').next().expect("an id").to_owned();
    let out = RingEdit::Transfer { id, to: None, spot: RingSpot::Free };
    edit_ring(&mut desk, Some("m"), out, None);
    assert_eq!(desk.trusted, [], "nothing to save");
    assert_eq!(asking(&desk.store, &desk.session), ["ring_inner.m.h"]);
}

/// What the item written as `section` asks to be trusted at.
fn asked(desk: &Desk, section: &str) -> (String, String) {
    let (_, pick) = desk.store.ring().picks().find(|(record, _)| record == section).expect("held");
    let Some(RingTarget::Tile(tile)) = &pick.target else {
        panic!("a pick");
    };
    untrusted_ring_pick(desk.store.ring(), section, tile, &|_, _| false).expect("it asks")
}
