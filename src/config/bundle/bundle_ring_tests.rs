//! A setup file's quick ring: the importer drops the item records and counts
//! them as left out, while the keys that travel arrive.

// -- Crate Imports --
use super::{BundlePart, ChordHolder, HeldChord, ImportContext, ImportMode, LeftOut, export_bundle, import_bundle};
use crate::config::start::{HotkeySetting, IdSource};
use crate::config::store_from_text;

struct Counting(u64);

impl IdSource for Counting {
    fn next_value(&mut self) -> u64 {
        self.0 += 1;
        self.0
    }
}

#[test]
fn ring_records_are_dropped_and_said_so_and_the_side_button_stays() {
    let theirs = store_from_text(
        "[quick_ring]\nside_button = back\nshape = signposts\n[ring_item.a]\nslot = 1\nname = Capture\n\
         [ring_inner.a.b]\nslot = 1\ntarget = builtin:snip\n",
    );
    let parts = [BundlePart::Look, BundlePart::Commands];
    let text = export_bundle(&theirs, &parts, &[], None, "2026-01-01").text;
    assert!(text.contains("shape = signposts") && !text.contains("side_button"), "{text}");
    assert!(text.contains("[ring_item.a]") && text.contains("[ring_inner.a.b]"), "{text}");
    let mine = store_from_text("");
    let context = ImportContext {
        source: &mut Counting(0),
        held_ids: &[],
        chords: &[],
        mode: ImportMode::AddPages,
    };
    let plan = import_bundle(&mine, text.as_bytes(), context).expect("a setup");
    assert!(plan.left_out.contains(&LeftOut::NotCarried(2)), "{:?}", plan.left_out);
    let after = mine.with_operations(&plan.operations).expect("applies").0;
    assert!(after.ring().items().is_empty());
    assert!(!after.line_texts().iter().any(|line| line.starts_with("[ring_")));
    assert!(after.line_texts().iter().any(|line| line == "shape = signposts"));
}

#[test]
fn the_ring_s_shortcut_travels_with_the_keyboard_and_never_takes_a_chord_in_use() {
    let theirs = store_from_text("[quick_ring]\nhotkey = ctrl+alt+space\nshape = signposts\n");
    let look = export_bundle(&theirs, &[BundlePart::Look], &[], None, "2026-01-01").text;
    assert!(!look.contains("hotkey"), "{look}");
    let text = export_bundle(&theirs, &[BundlePart::Keyboard], &[], None, "2026-01-01").text;
    assert!(text.contains("hotkey = ctrl+alt+space") && !text.contains("shape"), "{text}");
    let mine = store_from_text("");
    let imported = |chords: &[HeldChord]| {
        let context = ImportContext { source: &mut Counting(0), held_ids: &[], chords, mode: ImportMode::AddPages };
        let plan = import_bundle(&mine, text.as_bytes(), context).expect("a setup");
        (mine.with_operations(&plan.operations).expect("applies").0.look().ring.hotkey, plan.left_out)
    };
    let HotkeySetting::Chord(chord) = HotkeySetting::parse("ctrl+alt+space").expect("a chord") else {
        panic!("a chord");
    };
    assert_eq!(imported(&[]).0, Some(HotkeySetting::Chord(chord)));
    let (hotkey, left_out) = imported(&[HeldChord { holder: ChordHolder::Tray, chord }]);
    assert_eq!(hotkey, None);
    assert_eq!(left_out.len(), 1, "{left_out:?}");
}
