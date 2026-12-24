//! A setup file's quick ring: the importer drops the item records and counts
//! them as left out, while the keys that travel arrive.

// -- Crate Imports --
use super::{BundlePart, ImportContext, ImportMode, LeftOut, export_bundle, import_bundle};
use crate::config::start::IdSource;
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
