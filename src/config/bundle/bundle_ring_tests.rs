//! The quick ring in a setup file: both rings arriving as they were, their
//! commands and routines renamed with them; the person's own items kept in
//! place; hostile and broken records left out and counted; nothing trusted
//! and the side button staying; a file with no ring, and the shortcut
//! screened as every other.

// -- Crate Imports --
use super::bundle_hostile_tests::{applied, import_with, written};
use super::{
    BundlePart, ChordHolder, HeldChord, ImportContext, ImportMode, ImportPlan, LeftOut, RingOpens, came_from_import, export_bundle,
    import_bundle,
};
use crate::config::ring::{RingContent, RingTarget, untrusted_ring_pick};
use crate::config::start::{HotkeySetting, IdSource, LABEL_TEXT_CAP, TileTarget};
use crate::config::{SettingsStore, store_from_text};

struct Counting(u64);

impl IdSource for Counting {
    fn next_value(&mut self) -> u64 {
        self.0 += 1;
        self.0
    }
}

const HEAD: &str = "[export]\nschema = 1\nparts = look, bar, start, commands, keyboard\n";

const THEIRS: &str = "[quick_ring]\nside_button = back\nmouse_click = alt+right\nsize = large\n\
    [command.c]\nkind = search\nname = Find\nquery = x\n\
    [routine.r]\nname = Morning\n[routine_step.r.s]\norder = 1\nkind = command\ntarget = command.c\n\
    [ring_item.a]\nslot = 2\nname = Capture\n\
    [ring_inner.a.x]\nslot = 1\ntarget = builtin:snip\n\
    [ring_inner.a.y]\nslot = 5\ntarget = command.c\nlabel = Look up\n\
    [ring_item.b]\nslot = 3\ntarget = routine.r\n\
    [ring_item.d]\nslot = 5\ntarget = path:C:\\Users\\Lena\\x.exe\n\
    [ring_item.e]\nslot = 6\ntarget = hive.h\n\
    [ring_item.f]\nslot = 8\ntarget = app:Contoso.Notes\ntarget_path = C:\\Notes\\notes.exe\nlabel = Notes\n";

/// The setup file `text` exports to.
fn exported(text: &str) -> String {
    export_bundle(&store_from_text(text), &BundlePart::DEFAULT, &[], Some(r"C:\Users\Lena"), "2026-01-01").text
}

fn planned(store: &SettingsStore, text: &str) -> ImportPlan {
    import_with(store, text, &[], ImportMode::AddPages)
}

/// Each item as its slot, its name and what it opens, a command or a routine
/// by its name, an inner item under `parent/`.
fn shown(store: &SettingsStore) -> Vec<String> {
    let start = store.start();
    let mut lines = Vec::new();
    let opened = |target: Option<&RingTarget>| match target {
        Some(RingTarget::Tile(TileTarget::Command(id))) => {
            start.commands().iter().find(|command| command.id == *id).expect("held").name.clone()
        }
        Some(RingTarget::Tile(TileTarget::Routine(id))) => {
            start.routines().iter().find(|routine| routine.id == *id).expect("held").name.clone()
        }
        other => other.map_or_else(|| "?".to_owned(), RingTarget::to_text),
    };
    for item in store.ring().items() {
        let RingContent::Second { name, items } = &item.content else {
            let RingContent::Pick(pick) = &item.content else { continue };
            lines.push(format!("{} {} {}", item.slot, pick.label.as_deref().unwrap_or("-"), opened(pick.target.as_ref())));
            continue;
        };
        lines.push(format!("{} {name}", item.slot));
        for inner in items {
            if let RingContent::Pick(pick) = &inner.content {
                let label = pick.label.as_deref().unwrap_or("-");
                lines.push(format!("{}/{} {label} {}", item.slot, inner.slot, opened(pick.target.as_ref())));
            }
        }
    }
    lines
}

fn left(plan: &ImportPlan, kind: fn(usize) -> LeftOut) -> usize {
    let probe = std::mem::discriminant(&kind(0));
    let of = plan.left_out.iter().find(|left| std::mem::discriminant(*left) == probe);
    match of {
        Some(LeftOut::Unresolved(count) | LeftOut::AlreadyThere(count) | LeftOut::RingFull(count) | LeftOut::NotCarried(count)) => *count,
        _ => 0,
    }
}

#[test]
fn both_rings_arrive_as_they_were_with_their_commands_and_routines_renamed() {
    let text = exported(THEIRS);
    assert!(!text.contains("side_button") && !text.contains("mouse_click") && text.contains("size = large"), "{text}");
    // The person's own records hold the very ids the file uses.
    let mine = store_from_text("[command.c]\nkind = search\nname = Mine\nquery = y\n[routine.r]\nname = Mine too\n[hive.h]\nname = Work\n");
    let plan = planned(&mine, &text);
    assert_eq!((plan.ring_items, plan.commands, plan.routines), (7, 1, 1));
    assert!(plan.left_out.is_empty(), "{:?}", plan.left_out);
    let after = applied(&mine, &plan);
    let expected: Vec<String> =
        shown(&store_from_text(THEIRS)).iter().map(|line| line.replace(r"C:\Users\Lena", "%USERPROFILE%")).collect();
    assert_eq!(shown(&after), expected);
    assert!(after.ring().items().iter().all(|item| item.id.len() == 8), "fresh ids");
    assert!(!after.line_texts().iter().any(|line| line.starts_with("side_button") || line.starts_with("mouse_click")));
    assert_eq!(after.start().commands().len(), 2);
    // The same file again adds nothing to the ring.
    let again = planned(&after, &text);
    assert_eq!((again.ring_items, left(&again, LeftOut::AlreadyThere)), (0, 7));
    assert_eq!(shown(&applied(&after, &again)), shown(&after));
}

#[test]
fn the_person_s_items_keep_their_slots_and_what_does_not_fit_stays_out() {
    let mine = store_from_text(
        "[ring_item.a]\nslot = 2\ntarget = builtin:lock\n[ring_item.b]\nslot = 3\nname = Mine\n\
         [ring_inner.b.c]\nslot = 1\ntarget = builtin:snip\n",
    );
    let after = applied(&mine, &planned(&mine, &exported(THEIRS)));
    let lines = shown(&after);
    // Slots 5 and 8 were free; the two whose slots were not go to 1 and 4.
    assert_eq!(lines[0], "1 Capture");
    assert!(lines.contains(&"1/5 Look up Find".to_owned()), "{lines:?}");
    assert!(lines.contains(&"2 - builtin:lock".to_owned()) && lines.contains(&"3/1 - builtin:snip".to_owned()), "{lines:?}");
    assert!(lines.contains(&"4 - Morning".to_owned()), "{lines:?}");
    let full: String =
        (1..=7).map(|slot| format!("[ring_item.m{slot}]\nslot = {slot}\ntarget = path:C:\\{slot}\n")).collect();
    let full = store_from_text(&full);
    let plan = planned(&full, &exported(THEIRS));
    assert_eq!((plan.ring_items, left(&plan, LeftOut::RingFull)), (1, 5), "a second ring stays out whole");
    assert_eq!(applied(&full, &plan).ring().items().len(), 8);
}

#[test]
fn hostile_and_broken_items_stay_out_whole_and_are_counted() {
    let nine: String = (1..=9).map(|slot| format!("[ring_item.i{slot}]\nslot = {slot}\ntarget = builtin:lock\n")).collect();
    let none = store_from_text("");
    // Body, items written, items left out as they cannot run.
    let cases = [
        (nine.as_str(), 8, 1),
        ("[ring_item.a]\nslot = 1\ntarget = hive.h\n", 0, 1),
        ("[ring_inner.gone.x]\nslot = 1\ntarget = builtin:lock\n", 0, 1),
        ("[ring_item.a]\nslot = 1\ntarget = builtin:lock\n[ring_inner.a.x]\nslot = 1\ntarget = builtin:snip\n", 1, 1),
        ("[ring_item.a]\nslot = 1\ntarget = builtin:shut_down\n[ring_item.b]\nslot = 2\ntarget = builtin:restart\n", 0, 2),
        ("[ring_item.a]\nslot = 1\nname = R\n[ring_inner.a.x]\nslot = 1\ntarget = builtin:sign_out\n", 1, 1),
        // Rings that would open themselves or each other.
        ("[ring_item.a]\nslot = 1\ntarget = ring_item.a\n[ring_item.b]\nslot = 2\nname = R\n[ring_inner.b.b]\nslot = 1\ntarget = ring_item.b\n", 0, 3),
        ("[ring_item.a]\nslot = 1\nname = R\n[ring_inner.a.a]\nslot = 1\nname = S\n", 1, 1),
        ("[ring_item.a]\nslot = 1\ntarget = command.gone\n[ring_item.b]\nslot = 2\ntarget = config:launcher.x\n", 0, 2),
        ("[ring_item.a]\nslot = 1\nname = R\n[ring_inner.a.x]\nslot = 1\ntarget = routine.gone\n", 0, 2),
        ("[ring_item.a]\nslot = 1\n[ring_item.b]\nslot = 0\ntarget = builtin:lock\n[ring_item.c]\ntarget = builtin:lock\n", 0, 3),
        ("[ring_item.a.b.c]\nslot = 1\ntarget = builtin:lock\n[ring_inner.x]\nslot = 1\n[ring_item.]\nslot = 1\n", 0, 3),
        ("[ring_item.a]\nslot = 1\ntarget = builtin:lock\n[ring_item.b]\nslot = 1\ntarget = builtin:snip\n", 1, 1),
    ];
    for (body, items, unresolved) in cases {
        let plan = planned(&none, &format!("{HEAD}{body}"));
        assert_eq!((plan.ring_items, left(&plan, LeftOut::Unresolved)), (items, unresolved), "{body}\n{:?}", plan.left_out);
        let after = applied(&none, &plan);
        let records = after.line_texts().iter().filter(|line| line.starts_with("[ring_")).count();
        assert_eq!(records, items, "{body}");
    }
}

#[test]
fn names_are_cut_and_keys_the_ring_does_not_know_stay_behind() {
    let long = "n".repeat(5000);
    let body = format!(
        "[ring_item.a]\nslot = 1\nname = {long}\nlater = 1\n[ring_inner.a.x]\nslot = 1\ntarget = builtin:lock\nlabel = {long}\u{7}\n"
    );
    let plan = planned(&store_from_text(""), &format!("{HEAD}{body}"));
    let lines = written(&plan);
    assert!(!lines.contains("later") && !lines.contains(&"n".repeat(LABEL_TEXT_CAP + 1)), "{lines}");
    assert_eq!((plan.ring_items, left(&plan, LeftOut::NotCarried)), (2, 1), "{:?}", plan.left_out);
}

#[test]
fn a_file_past_the_ring_s_limits_is_refused_whole() {
    let items: String = (0..=100).map(|at| format!("[ring_item.i{at}]\nslot = 1\ntarget = builtin:lock\n")).collect();
    let context = ImportContext { source: &mut Counting(0), held_ids: &[], chords: &[], mode: ImportMode::AddPages, healed: None };
    let refused = import_bundle(&store_from_text(""), format!("{HEAD}{items}").as_bytes(), context).err();
    assert!(matches!(refused, Some(super::ImportRefusal::TooMany(place, 100)) if super::RECORD_LIMITS[place].0 == "ring_item"));
}

#[test]
fn what_an_import_brings_asks_even_beside_the_same_item_trusted_and_the_review_lists_it() {
    let link = "[ring_item.a]\nslot = 1\ntarget = url:https://example.com\n";
    let mine = store_from_text(&link.replace("slot = 1", "slot = 4\nlabel = Mine"));
    let running = TileTarget::Url("https://example.com".to_owned());
    let trusted = untrusted_ring_pick(mine.ring(), "ring_item.a", &running, &|_, _| false).expect("it asked");
    let trusts = |record: &str, print: &str| (record, print) == (trusted.0.as_str(), trusted.1.as_str());
    let plan = planned(&mine, &format!("{HEAD}{link}"));
    let opens = RingOpens {
        label: String::new(),
        target: RingTarget::Tile(running.clone()),
        target_path: None,
        named: None,
        action: None,
    };
    assert_eq!(plan.ring, [opens]);
    let after = applied(&mine, &plan);
    let sections: Vec<String> = after.ring().picks().map(|(section, _)| section).collect();
    let [arrived, held] = sections.as_slice() else {
        panic!("{sections:?}");
    };
    assert!(untrusted_ring_pick(after.ring(), arrived, &running, &trusts).is_some(), "it asks");
    assert!(untrusted_ring_pick(after.ring(), held, &running, &trusts).is_none(), "the person's own still does not");
    assert!(came_from_import(&after, arrived) && !came_from_import(&after, held));
    let review = export_bundle(&mine, &BundlePart::DEFAULT, &[], None, "2026-01-01");
    let labels: Vec<&str> = review.ring.iter().map(|item| item.label.as_str()).collect();
    assert_eq!((labels, &review.ring[0].target), (vec!["Mine"], &plan.ring[0].target));
}

#[test]
fn a_file_without_a_ring_or_without_its_part_leaves_the_person_s_alone() {
    let mine = store_from_text(THEIRS);
    for mode in [ImportMode::AddPages, ImportMode::ReplacePages] {
        // As a Hexway from before the ring writes it.
        let older = import_with(&mine, &format!("{HEAD}[look]\nthickness = 40\n[page.q]\norder = 1\n"), &[], mode);
        assert_eq!(shown(&applied(&mine, &older)), shown(&mine));
    }
    let look = THEIRS.replace("Capture", "Other");
    let text = format!("[export]\nschema = 1\nparts = look, start\n{look}");
    let plan = planned(&mine, &text);
    assert_eq!(plan.ring_items, 0);
    assert_eq!(shown(&applied(&mine, &plan)), shown(&mine));
}

#[test]
fn free_slots_travel_with_the_items_of_both_rings() {
    let theirs = "[quick_ring]\nsize = large\nslots = 4\n[ring_item.m]\nslot = 2\nname = More\nslots = 3\n\
        [ring_inner.m.h]\nslot = 1\ntarget = builtin:lock\n";
    let text = exported(theirs);
    assert_eq!(text.matches("[quick_ring]").count(), 1, "{text}");
    let after = applied(&store_from_text(""), &planned(&store_from_text(""), &text));
    assert_eq!(after.ring().count(None), 4);
    let second = after.ring().items()[0].id.clone();
    assert_eq!(after.ring().count(Some(&second)), 3);
    let items_alone = export_bundle(&store_from_text(theirs), &[BundlePart::Commands], &[], None, "2026-01-01").text;
    assert!(items_alone.contains("[quick_ring]\nslots = 4\n"), "{items_alone}");
    let older = text.replace("slots = 4\n", "").replace("slots = 3\n", "");
    let after = applied(&store_from_text(""), &planned(&store_from_text(""), &older));
    assert_eq!(after.ring().count(None), 2, "a file without a count ends at its last item");
}

#[test]
fn one_undo_takes_the_whole_import_back() {
    use crate::config::{History, Step, StepDirection, plan_step};
    let mine = store_from_text("[ring_item.a]\nslot = 2\ntarget = builtin:lock\n");
    let plan = planned(&mine, &exported(THEIRS));
    let (after, changes) = mine.with_operations(&plan.operations).expect("applies");
    let mut history = History::new();
    history.record(Step { label: String::new(), changes });
    let step = history.take_undo().expect("one step");
    let undo = plan_step(&step, &after, StepDirection::Undo);
    assert_eq!(undo.skipped, 0);
    let back = after.with_operations(&undo.operations).expect("applies").0;
    assert_eq!((back.ring(), back.start().commands().len()), (mine.ring(), 0));
}

#[test]
fn the_ring_s_shortcut_travels_with_the_keyboard_and_never_takes_a_chord_in_use() {
    let theirs = store_from_text("[quick_ring]\nhotkey = ctrl+alt+space\nshape = signposts\n");
    let look = export_bundle(&theirs, &[BundlePart::Look], &[], None, "2026-01-01").text;
    assert!(!look.contains("hotkey") && look.contains("shape = signposts"), "{look}");
    let mine = store_from_text("");
    let shape = applied(&mine, &planned(&mine, &look)).look().ring.shape;
    assert_eq!(shape, Some(crate::ring::Shape::Signposts), "it comes with the look");
    let text = export_bundle(&theirs, &[BundlePart::Keyboard], &[], None, "2026-01-01").text;
    assert!(text.contains("hotkey = ctrl+alt+space") && !text.contains("shape"), "{text}");
    let mine = store_from_text("");
    let imported = |chords: &[HeldChord]| {
        let context = ImportContext { source: &mut Counting(0), held_ids: &[], chords, mode: ImportMode::AddPages, healed: None };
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
