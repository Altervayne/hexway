//! Stored bar pins, Start tiles and quick ring items of a program an
//! installed app runs, made what pinning that program pins now
//! (`program_pin`): a `path:` record becomes an `app:` one falling back to
//! the program, so a Squirrel app's pin survives its next update. Only from a
//! complete list of the installed apps, and never onto an app a record of the
//! same class, or of the same ring, opens already: of several records of one
//! app, the first in effective order alone. A record
//! keeps everything but its target keys, and the icon chosen for its program
//! is copied to the app (`retarget_record`). A rewritten record is an `app:`
//! one and never a candidate again, so a second pass plans nothing. Trust is
//! carried as it stood, never granted: each rewritten record's entry before
//! and after, the new one trusted only where the old one was. A `config.ini`
//! launcher is counted, never written.

// -- Std Imports --
use std::collections::BTreeMap;

// -- Crate Imports --
use super::app_lookup::{AppLookup, same_pin_target};
use super::pin_target::{PinTarget, program_pin};
use crate::config::{
    LauncherEntry, RingTarget, SettingsStore, StartLayout, StoreOperation, SystemIdSource, TileTarget, made_pin_trust,
    resolve_start_layout, retarget_record,
    untrusted_pin, untrusted_ring_pick, untrusted_tile,
};

/// A record's section and the fingerprint its trust is checked at.
pub(in crate::app) type TrustEntry = (String, String);

/// What healing the stored pins, tiles and ring items does.
#[derive(Debug, Default, PartialEq)]
pub(in crate::app) struct PinHeal {
    /// One step: every rewritten record and each icon copied.
    pub(in crate::app) operations: Vec<StoreOperation>,
    /// Each rewritten record's trust entry before and after it.
    pub(in crate::app) trust: Vec<(TrustEntry, TrustEntry)>,
    /// How many pins, tiles and ring items are rewritten.
    pub(in crate::app) records: usize,
    /// How many `config.ini` launchers run a program an installed app runs.
    pub(in crate::app) launchers: usize,
}

/// The healing of `store`'s pins and ring items and of the tiles `layout`
/// shows, as `lookup` lists the installed apps; nothing while the list is not
/// complete (`apps_known`). `source` and `held_ids` draw the ids of copied
/// icons.
pub(in crate::app) fn plan_pin_heal(
    store: &SettingsStore,
    layout: &StartLayout,
    (lookup, apps_known): (&AppLookup, bool),
    (source, held_ids): (&mut SystemIdSource, &[String]),
) -> PinHeal {
    let mut heal = PinHeal::default();
    if !apps_known {
        return heal;
    }
    let mut healed = store.clone();
    let mut opened: Vec<TileTarget> = store.pins().iter().map(|pin| pin.target.clone()).collect();
    for pin in store.pins() {
        let Some(pinned) = candidate(&pin.target, &mut opened, lookup) else {
            continue;
        };
        let section = pin.record_name();
        if retarget(&mut healed, (&section, &pin.target, &pinned), (&mut *source, held_ids), &mut heal) {
            let before = untrusted_pin(store.pins(), &pin.id, &pin.target, &|_, _| false);
            let after = made_pin_trust(healed.pins(), &pin.id).into_iter().next();
            heal.trust.extend(before.zip(after));
        }
    }
    let tiles = || layout.tiles().filter_map(|tile| Some((tile, tile.target.as_ref()?)));
    let mut opened: Vec<TileTarget> = tiles().map(|(_, target)| target.clone()).collect();
    for (tile, target) in tiles() {
        if tile.locked {
            heal.launchers += usize::from(matches!(target, TileTarget::Path(program) if program_pin(program, lookup).is_some()));
            continue;
        }
        let Some(section) = tile.record.as_deref() else {
            continue;
        };
        let Some(pinned) = candidate(target, &mut opened, lookup) else {
            continue;
        };
        if retarget(&mut healed, (section, target, &pinned), (&mut *source, held_ids), &mut heal) {
            let before = untrusted_tile(store.start(), section, target, &|_, _| false);
            let running = pinned.target_path.clone().map(TileTarget::Path);
            let after = running.and_then(|running| untrusted_tile(healed.start(), section, &running, &|_, _| false));
            heal.trust.extend(before.zip(after));
        }
    }
    heal_ring(store, &mut healed, lookup, (source, held_ids), &mut heal);
    heal
}

/// Heal what `operations` leave of `store` within them, and return the trust
/// the healing carries. A record they insert is inserted healed: rewritten
/// after, it would read as changed since, and an undo would keep what holds
/// it. `launchers` are `config.ini`'s; the rest as `plan_pin_heal`.
pub(in crate::app) fn heal_within(
    (store, operations): (&SettingsStore, &mut Vec<StoreOperation>),
    launchers: &[LauncherEntry],
    known: (&AppLookup, bool),
    ids: (&mut SystemIdSource, &[String]),
) -> Vec<(TrustEntry, TrustEntry)> {
    let Ok((after, _)) = store.with_operations(operations) else {
        return Vec::new();
    };
    let heal = plan_pin_heal(&after, &resolve_start_layout(after.start(), launchers), known, ids);
    for operation in heal.operations {
        let StoreOperation::SetKey { section, key, value } = &operation else {
            operations.push(operation);
            continue;
        };
        let inserted = operations.iter_mut().find_map(|held| match held {
            StoreOperation::InsertRecord { section: name, lines, .. } if name.eq_ignore_ascii_case(section) => Some(lines),
            _ => None,
        });
        let Some(lines) = inserted else {
            operations.push(operation);
            continue;
        };
        let healed = format!("{key} = {value}");
        match lines.iter_mut().find(|line| line.split('=').next().is_some_and(|held| held.trim().eq_ignore_ascii_case(key))) {
            Some(line) => *line = healed,
            None => lines.push(healed),
        }
    }
    heal.trust
}

/// Heal the quick ring's items on `healed`, as pins are, each ring apart: the
/// first and every second ring may hold the same app.
fn heal_ring(
    store: &SettingsStore,
    healed: &mut SettingsStore,
    lookup: &AppLookup,
    (source, held_ids): (&mut SystemIdSource, &[String]),
    heal: &mut PinHeal,
) {
    let picks = || {
        store.ring().picks().filter_map(|(section, pick)| match &pick.target {
            Some(RingTarget::Tile(target)) => Some((section, target)),
            _ => None,
        })
    };
    // An item's section is its ring's name and its own id.
    let ring_of = |section: &str| section.rsplit_once('.').map(|(ring, _)| ring.to_owned()).unwrap_or_default();
    let mut opened: BTreeMap<String, Vec<TileTarget>> = BTreeMap::new();
    for (section, target) in picks() {
        opened.entry(ring_of(&section)).or_default().push(target.clone());
    }
    for (section, target) in picks() {
        let Some(pinned) = candidate(target, opened.entry(ring_of(&section)).or_default(), lookup) else {
            continue;
        };
        if retarget(healed, (&section, target, &pinned), (&mut *source, held_ids), heal) {
            let before = untrusted_ring_pick(store.ring(), &section, target, &|_, _| false);
            let running = pinned.target_path.map(TileTarget::Path);
            let after = running.and_then(|running| untrusted_ring_pick(healed.ring(), &section, &running, &|_, _| false));
            heal.trust.extend(before.zip(after));
        }
    }
}

/// The new entries of `trust`'s records whose old entry `trusted` trusts.
pub(in crate::app) fn carried_entries(
    trust: &[(TrustEntry, TrustEntry)],
    trusted: &dyn Fn(&str, &str) -> bool,
) -> Vec<TrustEntry> {
    trust
        .iter()
        .filter(|((record, fingerprint), _)| trusted(record, fingerprint))
        .map(|(_, after)| after.clone())
        .collect()
}

/// What a record opening `target` becomes, when it is a program an installed
/// app runs and no record of its class in `opened` opens that app yet; the
/// app then counts as opened.
fn candidate(target: &TileTarget, opened: &mut Vec<TileTarget>, lookup: &AppLookup) -> Option<PinTarget> {
    let TileTarget::Path(program) = target else {
        return None;
    };
    let pinned = program_pin(program, lookup)?;
    if opened.iter().any(|held| same_pin_target(held, &pinned.target)) {
        return None;
    }
    opened.push(pinned.target.clone());
    Some(pinned)
}

/// Point the record `section`, opening `from`, at `pinned` on `healed`,
/// adding its operations to `heal`. Returns whether it applied.
fn retarget(
    healed: &mut SettingsStore,
    (section, from, pinned): (&str, &TileTarget, &PinTarget),
    (source, held_ids): (&mut SystemIdSource, &[String]),
    heal: &mut PinHeal,
) -> bool {
    let Some(program) = pinned.target_path.as_deref() else {
        return false;
    };
    let operations = retarget_record(healed, section, (from, &pinned.target), program, (source, held_ids));
    let Ok((next, _)) = healed.with_operations(&operations) else {
        return false;
    };
    *healed = next;
    heal.operations.extend(operations);
    heal.records += 1;
    true
}
