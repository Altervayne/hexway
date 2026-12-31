//! A setup file's quick ring, after its commands and routines. The person's
//! items stay where they are: each item the file brings takes its own slot
//! when it is free, else the first free one, a second ring with the items it
//! holds, and what no slot is left for is left out and counted. An item the
//! person's ring already has, once healed, is not added again. An item naming
//! a command or a routine opens the one the import mapped it to, or stays
//! out; one that opens a hive, which never travels, stays out unless the
//! person has it. Items are written as read, never as the file spells them,
//! their names through a label's normalization, and each is marked as
//! imported, which its first ask says. Free slots the file saves after the
//! last item, of the first ring or of a second ring it brings, come along.

// -- Crate Imports --
use super::held::AppPrograms;
use super::import::{Healed, ImportPlan, LeftOut};
use super::import_records::{Map, insert, marked};
use super::ring_opens::ring_opens;
use crate::config::ini::IniDocument;
use crate::config::records::{RecordClass, record_class_of};
use crate::config::ring::{
    KEY_RING_SLOTS, RING_SLOTS, RingContent, RingItem, RingPick, RingRecords, RingTarget, SECTION_QUICK_RING, ring_record,
};
use crate::config::settings::{SettingsStore, StoreOperation};
use crate::config::start::{IdDrawer, TileTarget, normalize_label_text};

/// What an item opens, as a record writes it.
#[derive(Clone, Debug, PartialEq, Eq)]
struct Pick {
    target: RingTarget,
    label: String,
    target_path: Option<String>,
}

impl Pick {
    /// The item once healed.
    fn healed(&self, healed: Healed<'_>) -> Pick {
        let app = match &self.target {
            RingTarget::Tile(TileTarget::Path(program)) => healed(program),
            _ => None,
        };
        app.map_or_else(|| self.clone(), |(app, program)| Pick {
            target: RingTarget::Tile(app),
            label: self.label.clone(),
            target_path: Some(program),
        })
    }

    /// Whether the person's item and `other`, a file's, are one: once healed,
    /// or, while no app is known, one opening the program the other's app
    /// falls back to. A program several of `apps` share is none of the file's.
    fn is(&self, other: &Pick, (healed, apps): (Option<Healed<'_>>, &AppPrograms)) -> bool {
        if let Some(healed) = healed {
            return self.healed(healed) == other.healed(healed);
        }
        let falls_back_to = |app: &Pick, path: &Pick| match (&app.target, &app.target_path, &path.target) {
            (RingTarget::Tile(TileTarget::App(_)), Some(fallback), RingTarget::Tile(TileTarget::Path(program))) => {
                fallback.eq_ignore_ascii_case(program)
            }
            _ => false,
        };
        self == other || (self.label == other.label && (falls_back_to(self, other) || (falls_back_to(other, self) && !other.target_path.as_deref().is_some_and(|program| apps.is_shared(program)))))
    }
}

/// An item's own keys, with the items of the ring it opens by slot.
#[derive(Clone, Debug, PartialEq, Eq)]
enum Arriving {
    Pick(Pick),
    /// `slots` is how many the file gives the second ring.
    Second { name: String, items: Vec<(u8, Pick)>, slots: u8 },
}

impl Arriving {
    /// `item` of `ring`, its command or routine as `map_target` has it; `None`
    /// when nothing of it can be opened. The count is of its items that cannot.
    fn read(
        ring: &RingRecords,
        item: &RingItem,
        map_target: &dyn Fn(&RingTarget) -> Option<RingTarget>,
    ) -> (Option<Arriving>, usize) {
        let pick_of = |pick: &RingPick| {
            Some(Pick {
                target: map_target(pick.target.as_ref()?)?,
                label: normalize_label_text(pick.label.as_deref().unwrap_or_default()),
                target_path: pick.target_path.clone(),
            })
        };
        match &item.content {
            RingContent::Pick(pick) => {
                let read = pick_of(pick).map(Arriving::Pick);
                let lost = usize::from(read.is_none());
                (read, lost)
            }
            RingContent::Second { name, items: held } => {
                let inner = |item: &RingItem| match &item.content {
                    RingContent::Pick(pick) => Some((item.slot, pick_of(pick)?)),
                    RingContent::Second { .. } => None,
                };
                let items: Vec<(u8, Pick)> = held.iter().filter_map(inner).collect();
                let lost = held.len() - items.len();
                let name = normalize_label_text(name);
                // A second ring that lost all it held opens nothing.
                if name.is_empty() || (items.is_empty() && lost > 0) {
                    return (None, held.len() + 1);
                }
                let slots = ring.count(Some(&item.id));
                (Some(Arriving::Second { name, items, slots }), lost)
            }
        }
    }

    /// Whether both are one item, a second ring with every item it holds.
    fn is(&self, other: &Arriving, known: (Option<Healed<'_>>, &AppPrograms)) -> bool {
        match (self, other) {
            (Arriving::Pick(pick), Arriving::Pick(other)) => pick.is(other, known),
            (Arriving::Second { name, items, .. }, Arriving::Second { name: other_name, items: others, .. }) => {
                let mut pairs = items.iter().zip(others);
                name == other_name && items.len() == others.len() && pairs.all(|((slot, pick), (at, other))| slot == at && pick.is(other, known))
            }
            _ => false,
        }
    }

    /// The apps it opens, each with the program it falls back to.
    fn apps(&self) -> Vec<(&TileTarget, &str)> {
        let picks: Vec<&Pick> = match self {
            Arriving::Pick(pick) => vec![pick],
            Arriving::Second { items, .. } => items.iter().map(|(_, pick)| pick).collect(),
        };
        picks
            .into_iter()
            .filter_map(|pick| match (&pick.target, &pick.target_path) {
                (RingTarget::Tile(target), Some(program)) => Some((target, program.as_str())),
                _ => None,
            })
            .collect()
    }

    /// How many records it writes.
    fn records(&self) -> usize {
        match self {
            Arriving::Pick(_) => 1,
            Arriving::Second { items, .. } => 1 + items.len(),
        }
    }
}

/// Plan the ring `bundle`, read from `document`, brings into `plan`.
pub(super) fn plan_ring(
    (store, healed): (&SettingsStore, Option<Healed<'_>>),
    (bundle, document): (&SettingsStore, &IniDocument),
    ids: &mut IdDrawer<'_>,
    map: &Map,
    plan: &mut ImportPlan,
) {
    let is_ring = |name: &str| matches!(record_class_of(name), Some(RecordClass::RingItem | RecordClass::RingInner));
    let unknown = map.unknown.iter().filter(|(section, _)| is_ring(section)).count();
    plan.leave_out(LeftOut::NotCarried, unknown);
    // What the ring's own reading refused: a bad or a taken slot, an item
    // under no second ring, a target that ends the session.
    let written = document.sections().iter().filter(|section| is_ring(&section.name)).count();
    plan.leave_out(LeftOut::Unresolved, written.saturating_sub(records_in(bundle.ring())));
    let mapped = |target: &RingTarget| match target {
        RingTarget::Tile(TileTarget::Command(_) | TileTarget::Routine(_)) => RingTarget::parse(&map.get(&target.to_text())?).ok(),
        // A `config.ini` launcher is the exporting PC's own.
        RingTarget::Tile(TileTarget::Launcher(_)) => None,
        RingTarget::Hive(id) if !store.hives().iter().any(|hive| hive.id == *id) => None,
        other => Some(other.clone()),
    };
    let as_held = |target: &RingTarget| Some(target.clone());
    let mine = store.ring().items();
    let held: Vec<Arriving> = mine.iter().filter_map(|item| Arriving::read(store.ring(), item, &as_held).0).collect();
    let mut apps = AppPrograms::of(document);
    for (target, program) in held.iter().flat_map(Arriving::apps) {
        apps.add(target, Some(program));
    }
    let mut taken: Vec<u8> = mine.iter().map(|item| item.slot).collect();
    let mut settled: Vec<(u8, Arriving)> = Vec::new();
    let mut displaced: Vec<Arriving> = Vec::new();
    for item in bundle.ring().items() {
        let (read, lost) = Arriving::read(bundle.ring(), item, &mapped);
        plan.leave_out(LeftOut::Unresolved, lost);
        match read {
            None => {}
            Some(read) if held.iter().any(|held| held.is(&read, (healed, &apps))) => plan.leave_out(LeftOut::AlreadyThere, read.records()),
            Some(read) if taken.contains(&item.slot) => displaced.push(read),
            Some(read) => {
                taken.push(item.slot);
                settled.push((item.slot, read));
            }
        }
    }
    for item in displaced {
        match (1..=RING_SLOTS).find(|slot| !taken.contains(slot)) {
            Some(slot) => {
                taken.push(slot);
                settled.push((slot, item));
            }
            None => plan.leave_out(LeftOut::RingFull, item.records()),
        }
    }
    let last = taken.iter().copied().max().unwrap_or(0);
    let first = plan.operations.len();
    for (slot, item) in settled {
        write(slot, item, ids, plan);
    }
    let brought: Vec<&str> = plan.operations[first..]
        .iter()
        .filter_map(|operation| match operation {
            StoreOperation::InsertRecord { section, .. } => Some(section.as_str()),
            _ => None,
        })
        .collect();
    if brought.is_empty() {
        return;
    }
    if let Ok((written, _)) = store.with_operations(&plan.operations) {
        plan.ring = ring_opens(&written, store.hives(), &|section| brought.contains(&section));
    }
    let slots = bundle.ring().count(None);
    if slots > last && slots > store.ring().count(None) {
        plan.operations.push(StoreOperation::SetKey {
            section: SECTION_QUICK_RING.to_owned(),
            key: KEY_RING_SLOTS.to_owned(),
            value: slots.to_string(),
        });
    }
}

/// The records behind `ring`'s items.
fn records_in(ring: &RingRecords) -> usize {
    let inner = |item: &RingItem| match &item.content {
        RingContent::Second { items, .. } => items.len(),
        RingContent::Pick(_) => 0,
    };
    ring.items().iter().map(|item| 1 + inner(item)).sum()
}

/// Write `item` in `slot`, under fresh ids.
fn write(slot: u8, item: Arriving, ids: &mut IdDrawer<'_>, plan: &mut ImportPlan) {
    let id = ids.draw();
    let section = ring_record(None, &id);
    match item {
        Arriving::Pick(pick) => write_pick(&section, slot, pick, plan),
        Arriving::Second { name, items, slots } => {
            let mut keys = vec![format!("name = {name}")];
            let free_after = items.iter().map(|(slot, _)| *slot).max().is_some_and(|last| slots > last);
            keys.extend(free_after.then(|| format!("{KEY_RING_SLOTS} = {slots}")));
            write_record(&section, slot, keys, plan);
            for (slot, pick) in items {
                write_pick(&ring_record(Some(&id), &ids.draw()), slot, pick, plan);
            }
        }
    }
}

fn write_pick(section: &str, slot: u8, pick: Pick, plan: &mut ImportPlan) {
    let mut keys = vec![format!("target = {}", pick.target.to_text())];
    if !pick.label.is_empty() {
        keys.push(format!("label = {}", pick.label));
    }
    keys.extend(pick.target_path.map(|path| format!("target_path = {path}")));
    write_record(section, slot, keys, plan);
}

fn write_record(section: &str, slot: u8, keys: Vec<String>, plan: &mut ImportPlan) {
    let mut lines = vec![format!("[{section}]"), format!("slot = {slot}")];
    lines.extend(keys);
    plan.operations.push(insert(section, marked(lines)));
    plan.ring_items += 1;
}
