//! `[ring_item.<id>]` and `[ring_inner.<item>.<id>]`: the ring's items and
//! the items of a second ring, whose header names the item that opens it. A
//! second ring holds picks only, so there is one level. An item that cannot
//! be used stays in the file and takes no slot; two on one slot show the
//! first. A target of a kind Hexway does not know keeps its slot, so a newer
//! build's targets never free one.

// -- Crate Imports --
use super::keys::{KEY_RING_SLOTS, SECTION_QUICK_RING};
use super::target::RingTarget;
use crate::config::diagnostic::Diagnostic;
use crate::config::ini::{IniDocument, IniSection};
use crate::config::records::{RecordClass, header_parent, record_class_of};
use crate::config::start::{StartProblem, StartRecordSink, is_record_id};
use crate::config::trust::canonical_text;
use crate::config::values::{non_empty_value, read_value, report_unknown_keys};

/// How many slots the first ring has, and a second ring.
pub const RING_SLOTS: u8 = 8;
pub const INNER_SLOTS: u8 = 7;

// ###########
// # Records #
// ###########

/// What picking an item opens.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RingPick {
    /// `None` for a kind Hexway does not know.
    pub target: Option<RingTarget>,
    /// The person's own name for it.
    pub label: Option<String>,
    /// The program an app's shortcut pointed at when it was added.
    pub target_path: Option<String>,
    /// What the item's trust is fingerprinted on, besides what it opens.
    pub(super) canonical: String,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum RingContent {
    Pick(RingPick),
    /// A second ring: its name, and its items in slot order.
    Second { name: String, items: Vec<RingItem> },
}

/// An item of either ring.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RingItem {
    pub id: String,
    /// From 1, clockwise from the top.
    pub slot: u8,
    pub content: RingContent,
}

/// The section of the item `id`: of the first ring, or of the second ring
/// `parent` opens.
pub fn ring_record(parent: Option<&str>, id: &str) -> String {
    match parent {
        Some(parent) => format!("ring_inner.{parent}.{id}"),
        None => format!("ring_item.{id}"),
    }
}

/// The first ring's items, in slot order, and how many slots each ring is
/// saved as having.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct RingRecords {
    items: Vec<RingItem>,
    slots: u8,
    /// By the id of the item that opens the second ring.
    inner_slots: Vec<(String, u8)>,
}

impl RingRecords {
    pub fn items(&self) -> &[RingItem] {
        &self.items
    }

    /// How many slots the first ring has, or the second ring `parent` opens:
    /// up to its last item, further where free slots are saved after it, and
    /// none without an item.
    pub fn count(&self, parent: Option<&str>) -> u8 {
        let last = self.ring(parent).and_then(<[RingItem]>::last).map(|item| item.slot);
        last.map_or(0, |last| last.max(self.saved(parent)))
    }

    /// The slot count `settings.ini` writes for that ring; 0 where it writes
    /// none.
    pub(super) fn saved(&self, parent: Option<&str>) -> u8 {
        let Some(parent) = parent else {
            return self.slots;
        };
        self.inner_slots.iter().find(|(id, _)| id == parent).map_or(0, |(_, slots)| *slots)
    }

    /// Every item of both rings that opens something, each with its section.
    pub fn picks(&self) -> impl Iterator<Item = (String, &RingPick)> {
        let first = self.items.iter().map(|item| (None, item));
        let second = self.items.iter().flat_map(|item| {
            let inner = match &item.content {
                RingContent::Second { items, .. } => items.as_slice(),
                RingContent::Pick(_) => &[],
            };
            inner.iter().map(|held| (Some(item.id.as_str()), held))
        });
        first.chain(second).filter_map(|(parent, item)| match &item.content {
            RingContent::Pick(pick) => Some((ring_record(parent, &item.id), pick)),
            RingContent::Second { .. } => None,
        })
    }

    /// The items of the first ring, or of the second ring `parent` opens;
    /// `None` when `parent` opens none.
    pub fn ring(&self, parent: Option<&str>) -> Option<&[RingItem]> {
        let Some(parent) = parent else {
            return Some(&self.items);
        };
        self.items.iter().find(|item| item.id == parent).and_then(|item| match &item.content {
            RingContent::Second { items, .. } => Some(items.as_slice()),
            RingContent::Pick(_) => None,
        })
    }
}

// ###########
// # Reading #
// ###########

const ITEM_KEYS: [&str; 7] = ["slot", "target", "label", "target_path", "name", "origin", KEY_RING_SLOTS];
const INNER_KEYS: [&str; 5] = ["slot", "target", "label", "target_path", "origin"];

/// Read every ring record of a parsed `settings.ini`, reporting what cannot
/// be used.
pub(in crate::config) fn read_ring(document: &IniDocument, diagnostics: &mut Vec<Diagnostic>) -> RingRecords {
    let mut sink = StartRecordSink { diagnostics };
    let of_class = |class| document.sections().iter().filter(move |section| record_class_of(&section.name) == Some(class));
    let mut items: Vec<RingItem> = Vec::new();
    let mut inner_slots = Vec::new();
    for section in of_class(RecordClass::RingItem) {
        if let Some(item) = read_item(section, &mut sink) {
            let second = matches!(item.content, RingContent::Second { .. });
            let saved = second.then(|| read_count(section, INNER_SLOTS, &mut sink)).flatten();
            let id = item.id.clone();
            if place(&mut items, item, section, &mut sink) {
                inner_slots.extend(saved.map(|saved| (id, saved)));
            }
        }
    }
    let own = document.sections().iter().find(|section| section.name.eq_ignore_ascii_case(SECTION_QUICK_RING));
    let slots = own.and_then(|section| read_count(section, RING_SLOTS, &mut sink)).unwrap_or(0);
    let mut orphans: Vec<(String, usize, usize)> = Vec::new();
    for section in of_class(RecordClass::RingInner) {
        let id = section.name.rsplit('.').next().unwrap_or_default();
        let (Some(parent), true) = (header_parent(&section.name), is_record_id(id) && section.name.matches('.').count() == 2)
        else {
            sink.problem(section, StartProblem::BadName);
            continue;
        };
        let held = items.iter_mut().find(|item| parent == format!("ring_item.{}", item.id));
        match held.map(|item| &mut item.content) {
            Some(RingContent::Second { items: inner, .. }) => {
                report_unknown_keys(section, &INNER_KEYS, sink.diagnostics);
                let Some(slot) = read_slot(section, INNER_SLOTS, &mut sink) else {
                    continue;
                };
                if non_empty_value(section, "target").is_none() {
                    sink.problem(section, StartProblem::MissingKey { key: "target" });
                    continue;
                }
                if let Some(pick) = read_pick("ring_inner", section, &mut sink) {
                    let item = RingItem { id: id.to_ascii_lowercase(), slot, content: RingContent::Pick(pick) };
                    place(inner, item, section, &mut sink);
                }
            }
            Some(RingContent::Pick(_)) => sink.problem(section, StartProblem::BadParent { value: parent }),
            None => match orphans.iter_mut().find(|(name, _, _)| *name == parent) {
                Some((_, count, _)) => *count += 1,
                None => orphans.push((parent, 1, section.line_number)),
            },
        }
    }
    for (parent, count, line_number) in orphans {
        sink.problem_at(line_number, &parent, StartProblem::OrphansOf { count });
    }
    RingRecords { items, slots, inner_slots }
}

/// `slots`, from 1 to `last`, where the section writes it.
fn read_count(section: &IniSection, last: u8, sink: &mut StartRecordSink<'_>) -> Option<u8> {
    let parse = |value: &str| value.parse::<u8>().ok().filter(|slots| (1..=last).contains(slots)).ok_or(expected(last));
    read_value(section, KEY_RING_SLOTS, parse, "up to the last item", sink.diagnostics).map(|(slots, _)| slots)
}

fn expected(last: u8) -> &'static str {
    if last == RING_SLOTS { "a whole number from 1 to 8" } else { "a whole number from 1 to 7" }
}

/// Put `item` in slot order, unless an earlier one holds its slot; says
/// whether it was put.
fn place(items: &mut Vec<RingItem>, item: RingItem, section: &IniSection, sink: &mut StartRecordSink<'_>) -> bool {
    match items.binary_search_by_key(&item.slot, |held| held.slot) {
        Ok(_) => sink.problem(section, StartProblem::SlotTaken),
        Err(index) => {
            items.insert(index, item);
            return true;
        }
    }
    false
}

fn read_item(section: &IniSection, sink: &mut StartRecordSink<'_>) -> Option<RingItem> {
    let id = section.name.split_once('.').map_or("", |(_, id)| id);
    if !is_record_id(id) {
        sink.problem(section, StartProblem::BadName);
        return None;
    }
    report_unknown_keys(section, &ITEM_KEYS, sink.diagnostics);
    let slot = read_slot(section, RING_SLOTS, sink)?;
    let name = non_empty_value(section, "name");
    let content = match (non_empty_value(section, "target"), name) {
        (None, Some(name)) => {
            for key in ["label", "target_path"] {
                if non_empty_value(section, key).is_some() {
                    sink.problem(section, StartProblem::RingKeyIgnored { key });
                }
            }
            RingContent::Second { name, items: Vec::new() }
        }
        (None, None) => {
            sink.problem(section, StartProblem::MissingKey { key: "target" });
            return None;
        }
        (Some(_), name) => {
            if name.is_some() {
                sink.problem(section, StartProblem::RingKeyIgnored { key: "name" });
            }
            if non_empty_value(section, KEY_RING_SLOTS).is_some() {
                sink.problem(section, StartProblem::RingKeyIgnored { key: KEY_RING_SLOTS });
            }
            RingContent::Pick(read_pick("ring_item", section, sink)?)
        }
    };
    Some(RingItem { id: id.to_ascii_lowercase(), slot, content })
}

/// `slot`, from 1 to `last`; a record without one is not used.
fn read_slot(section: &IniSection, last: u8, sink: &mut StartRecordSink<'_>) -> Option<u8> {
    if non_empty_value(section, "slot").is_none() {
        sink.problem(section, StartProblem::MissingKey { key: "slot" });
        return None;
    }
    let parse = |value: &str| value.parse::<u8>().ok().filter(|slot| (1..=last).contains(slot)).ok_or(expected(last));
    read_value(section, "slot", parse, "no slot", sink.diagnostics).map(|(slot, _)| slot)
}

/// What a record of class `class` with a target opens; `None` for a target
/// that ends the session.
fn read_pick(class: &str, section: &IniSection, sink: &mut StartRecordSink<'_>) -> Option<RingPick> {
    let value = non_empty_value(section, "target").unwrap_or_default();
    let target = RingTarget::parse(&value).ok();
    if target.as_ref().is_some_and(RingTarget::ends_session) {
        sink.problem(section, StartProblem::RingEndsSession { value });
        return None;
    }
    if target.is_none() {
        sink.problem(section, StartProblem::RingUnknownTarget { value });
    }
    Some(RingPick {
        target,
        label: non_empty_value(section, "label"),
        target_path: non_empty_value(section, "target_path"),
        canonical: canonical_text(class, section),
    })
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::{RingContent, RingItem, read_ring};
    use crate::config::diagnostic::Diagnostic;
    use crate::config::ini::parse;
    use crate::config::ring::RingTarget;
    use crate::config::start::TileTarget;
    use crate::config::{decode, store_from_text};

    fn read(text: &str) -> (super::RingRecords, Vec<String>) {
        let text = decode::decode(text.as_bytes()).expect("decodes");
        let mut diagnostics: Vec<Diagnostic> = Vec::new();
        let document = parse(&text, &mut diagnostics);
        let records = read_ring(&document, &mut diagnostics);
        (records, diagnostics.iter().map(ToString::to_string).collect())
    }

    fn slots(items: &[RingItem]) -> Vec<(&str, u8)> {
        items.iter().map(|item| (item.id.as_str(), item.slot)).collect()
    }

    const RING: &str = "[ring_item.a2]\nslot = 3\nname = Capture\n[ring_inner.a2.b2]\nslot = 2\n\
        target = builtin:snip_window\n[ring_inner.A2.b1]\nslot = 1\ntarget = builtin:snip_region\n\
        [ring_item.A1]\nslot = 1\ntarget = hive.Writing\nlabel = Desk\n";

    #[test]
    fn a_build_that_does_not_know_the_new_keys_keeps_every_item() {
        // 1.4.2 reads these records by the same rule: a key it does not know
        // is reported and passed over. Here the new ones carry names no build
        // knows.
        let newer = "[quick_ring]\nslots = 8\n[ring_item.a]\nslot = 1\nname = More\nslots = 5\n[ring_inner.a.x]\nslot = 2\n\
                     target = builtin:lock\n[ring_item.b]\nslot = 3\ntarget = builtin:terminal\n";
        let (current, reports) = read(newer);
        assert!(reports.is_empty(), "{reports:?}");
        let (older, reports) = read(&newer.replace("slots = ", "later_slots = "));
        assert_eq!(reports.len(), 1, "{reports:?}");
        assert_eq!((older.items(), older.count(None)), (current.items(), 3), "only the free slots at the end are lost");
        assert_eq!(current.count(None), 8);
    }

    #[test]
    fn items_and_their_second_ring_read_in_slot_order() {
        let (records, reports) = read(RING);
        assert!(reports.is_empty(), "{reports:?}");
        assert_eq!(slots(records.items()), [("a1", 1), ("a2", 3)]);
        assert_eq!(slots(records.ring(Some("a2")).expect("a second ring")), [("b1", 1), ("b2", 2)]);
        assert!(records.ring(Some("a1")).is_none());
        let RingContent::Pick(pick) = &records.items()[0].content else {
            panic!("a pick");
        };
        assert_eq!(pick.target, Some(RingTarget::Hive("writing".to_owned())));
        assert_eq!(pick.label.as_deref(), Some("Desk"));
        assert_eq!(store_from_text(RING).ring(), &records);
    }

    #[test]
    fn the_first_item_on_a_slot_wins_in_both_rings() {
        let (records, reports) = read(
            "[ring_item.a]\nslot = 2\nname = R\n[ring_item.b]\nslot = 2\ntarget = builtin:lock\n\
             [ring_inner.a.c]\nslot = 1\ntarget = builtin:lock\n[ring_inner.a.d]\nslot = 1\ntarget = builtin:snip\n",
        );
        assert_eq!(slots(records.items()), [("a", 2)]);
        assert_eq!(slots(records.ring(Some("a")).expect("a second ring")), [("c", 1)]);
        assert_eq!(reports.len(), 2, "{reports:?}");
        assert!(reports[0].contains("ring_item.b") && reports[1].contains("ring_inner.a.d"), "{reports:?}");
    }

    #[test]
    fn an_inner_item_without_a_second_ring_is_reported_and_not_shown() {
        let (records, reports) = read(
            "[ring_item.a]\nslot = 1\ntarget = builtin:lock\n[ring_inner.a.b]\nslot = 1\ntarget = builtin:snip\n\
             [ring_inner.gone.c]\nslot = 1\ntarget = builtin:snip\n[ring_inner.only]\nslot = 1\n",
        );
        assert_eq!(slots(records.items()), [("a", 1)]);
        assert_eq!(reports.len(), 3, "{reports:?}");
        assert!(reports.iter().any(|line| line.contains("ring_item.gone")), "{reports:?}");
    }

    #[test]
    fn a_session_ending_target_is_refused_and_takes_no_slot() {
        for token in ["sign_out", "restart", "shut_down"] {
            let (records, reports) = read(&format!(
                "[ring_item.a]\nslot = 1\ntarget = builtin:{token}\n[ring_item.b]\nslot = 1\ntarget = builtin:lock\n"
            ));
            assert_eq!(slots(records.items()), [("b", 1)], "{token}");
            assert_eq!(reports.len(), 1, "{reports:?}");
        }
    }

    #[test]
    fn bad_values_are_reported_and_an_unknown_target_keeps_its_slot() {
        let (records, reports) = read(
            "[ring_item.a]\nslot = 9\ntarget = builtin:lock\n[ring_item.b]\ntarget = builtin:lock\n\
             [ring_item.c]\nslot = 4\n[ring_item.d]\nslot = 5\ntarget = live:clock\nlater = 1\n\
             [ring_item.e]\nslot = 6\nname = R\n[ring_inner.e.f]\nslot = 8\ntarget = builtin:lock\n",
        );
        assert_eq!(slots(records.items()), [("d", 5), ("e", 6)]);
        assert_eq!(reports.len(), 6, "{reports:?}");
        let RingContent::Pick(pick) = &records.items()[0].content else {
            panic!("a pick");
        };
        assert_eq!(pick.target, None);
        let (records, reports) = read("[ring_item.a]\nslot = 1\ntarget = builtin:lock\nname = x\n");
        assert_eq!((records.items().len(), reports.len()), (1, 1), "{reports:?}");
        let kept = RingTarget::Tile(TileTarget::Builtin("lock".to_owned()));
        assert!(matches!(&records.items()[0].content, RingContent::Pick(pick) if pick.target == Some(kept.clone())));
    }
}
