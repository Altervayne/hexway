//! Pinning to the bar and unpinning, as store operations: a pin is a new
//! `[pin.<id>]` record taking its place in the order (the pins after it move
//! down one), holding its target (and the program an `app:` pin falls back
//! to); unpinning removes the record and renumbers the rest, so the order
//! stays 1 to n. A pin made from Hexway's own menu is planned as two steps,
//! the record committed and then its trust saved (`pin_from_menu`), so the
//! trust can never be left out. Whether a target is pinned already is told
//! the way the caller compares targets, `%VAR%` paths expanded. A pin or a
//! tile pointed at another app changes its target keys alone, and the icon
//! the person chose for its old app is copied to the new one.

// -- Crate Imports --
use super::pin::made_pin_trust;
use crate::config::settings::{SettingsStore, StoreOperation};
use crate::config::start::{AppIconTarget, IdDrawer, IdSource, TileTarget, app_icon_for, app_icon_operations};

/// How two pin targets are told the same: as text, or with their paths
/// expanded and normalized, as the caller supplies.
pub type SameTarget<'compare> = &'compare dyn Fn(&TileTarget, &TileTarget) -> bool;

/// One step of a pin made from Hexway's own menu, in order.
#[derive(Clone, Debug, PartialEq)]
pub enum PinStep {
    /// Commit the pin's record and the order around it.
    Commit(Vec<StoreOperation>),
    /// Then trust it at what it runs, as `trust.ini` keeps entries.
    Trust(Vec<(String, String)>),
}

/// The steps that pin `target` from Hexway's own menu at `at`: its record,
/// then its trust, figured on the store as it will be. `None` when a pin of
/// that target, as `same` tells, is there already.
pub fn pin_from_menu(
    store: &SettingsStore,
    (target, target_path): (&TileTarget, Option<&str>),
    at: usize,
    (source, held_ids): (&mut dyn IdSource, &[String]),
    same: SameTarget<'_>,
) -> Option<(String, Vec<PinStep>)> {
    if pinned_id(store, target, same).is_some() {
        return None;
    }
    let (id, operations) = pin_to_bar(store, target, target_path, at, source, held_ids)?;
    let (pinned, _) = store.with_operations(&operations).ok()?;
    let trust = made_pin_trust(pinned.pins(), &id);
    Some((id, vec![PinStep::Commit(operations), PinStep::Trust(trust)]))
}

/// Targets told the same by their text, ignoring case.
pub fn same_target_text(first: &TileTarget, second: &TileTarget) -> bool {
    first.to_text().eq_ignore_ascii_case(&second.to_text())
}

/// The new pin's id and the operations that pin `target` at `at` in the pin
/// order (past the end means last), or `None` when a pin of that target is
/// already there.
pub fn pin_to_bar(
    store: &SettingsStore,
    target: &TileTarget,
    target_path: Option<&str>,
    at: usize,
    source: &mut dyn IdSource,
    held_ids: &[String],
) -> Option<(String, Vec<StoreOperation>)> {
    if !matches!(target, TileTarget::App(_) | TileTarget::Path(_)) {
        return None;
    }
    if pinned_id(store, target, &same_target_text).is_some() {
        return None;
    }
    let at = at.min(store.pins().len());
    let id = IdDrawer::new(source, store.start().span_names(), held_ids).draw();
    let mut lines = vec![
        format!("[pin.{id}]"),
        format!("order = {}", at + 1),
        format!("target = {}", target.to_text()),
    ];
    if let (TileTarget::App(_), Some(path)) = (target, target_path) {
        lines.push(format!("target_path = {path}"));
    }
    let mut operations = vec![StoreOperation::InsertRecord {
        section: format!("pin.{id}"),
        lines,
        after: None,
    }];
    // Every pin is numbered again, so a hand-written order with gaps keeps
    // its sequence around the new one.
    for (index, pin) in store.pins().iter().enumerate() {
        let place = if index < at { index + 1 } else { index + 2 };
        operations.push(StoreOperation::SetKey {
            section: pin.record_name(),
            key: "order".to_owned(),
            value: place.to_string(),
        });
    }
    Some((id, operations))
}

/// The id of the pin of `target`, as `same` tells targets apart, when there
/// is one.
pub fn pinned_id(store: &SettingsStore, target: &TileTarget, same: SameTarget<'_>) -> Option<String> {
    store
        .pins()
        .iter()
        .find(|pin| same(&pin.target, target))
        .map(|pin| pin.id.clone())
}

/// The operations that point the record `section`, a pin or a tile opening
/// `from`, at `target`, with `target_path` the program it falls back to. Its
/// order, label and icon keys stay as they are. The icon the person chose
/// for `from` everywhere is copied to `target`, unless `target` has one of
/// its own: the old one stays for every pin and tile still opening `from`,
/// and undo takes the copy away.
pub fn retarget_record(
    store: &SettingsStore,
    section: &str,
    (from, target): (&TileTarget, &TileTarget),
    target_path: &str,
    (source, held_ids): (&mut dyn IdSource, &[String]),
) -> Vec<StoreOperation> {
    let set = |key: &str, value: String| StoreOperation::SetKey {
        section: section.to_owned(),
        key: key.to_owned(),
        value,
    };
    let mut operations = vec![set("target", target.to_text()), set("target_path", target_path.to_owned())];
    let records = store.start();
    let held = |target: &TileTarget| {
        let target = AppIconTarget::of_tile(target)?;
        Some((app_icon_for(records.app_icons(), &target).cloned(), target))
    };
    if let (Some((Some(chosen), _)), Some((None, copied_to))) = (held(from), held(target)) {
        let icon = Some((&chosen.icon, chosen.shape));
        operations.extend(app_icon_operations(records, &copied_to, icon, source, held_ids));
    }
    operations
}

/// The operations that unpin the pin `id` and renumber the others.
pub fn unpin_from_bar(store: &SettingsStore, id: &str) -> Vec<StoreOperation> {
    let mut operations = vec![StoreOperation::RemoveRecord {
        section: format!("pin.{id}"),
    }];
    let kept = store.pins().iter().filter(|pin| pin.id != id);
    for (index, pin) in kept.enumerate() {
        operations.push(StoreOperation::SetKey {
            section: pin.record_name(),
            key: "order".to_owned(),
            value: (index + 1).to_string(),
        });
    }
    operations
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::{PinStep, pin_from_menu, pin_to_bar, pinned_id, same_target_text, unpin_from_bar};
    use crate::config::{TrustFile, untrusted_pin};
    use crate::config::start::IdSource;
    use crate::config::{StoreOperation, TileTarget, store_from_text};

    struct Counting(u64);

    impl IdSource for Counting {
        fn next_value(&mut self) -> u64 {
            self.0 += 1;
            self.0
        }
    }

    #[test]
    fn a_pin_past_the_end_goes_last_and_a_target_already_pinned_is_not_pinned_twice() {
        let store = store_from_text("[pin.a]\norder = 1\ntarget = app:Calc!App\n");
        let target = TileTarget::Path("C:\\Tools\\x.exe".to_owned());
        let (id, operations) =
            pin_to_bar(&store, &target, None, usize::MAX, &mut Counting(0), &[]).expect("pinned");
        let (next, _) = store.with_operations(&operations).expect("applies");
        let ids: Vec<&str> = next.pins().iter().map(|pin| pin.id.as_str()).collect();
        assert_eq!(ids, ["a", id.as_str()]);
        let again = TileTarget::App("CALC!app".to_owned());
        assert!(pin_to_bar(&store, &again, None, 0, &mut Counting(0), &[]).is_none());
    }

    #[test]
    fn a_pin_takes_its_place_in_the_order_and_the_pins_after_it_move_down() {
        let store = store_from_text(
            "[pin.a]\norder = 1\ntarget = path:C:\\a.exe\n[pin.b]\norder = 2\ntarget = path:C:\\b.exe\n\
             [pin.c]\norder = 3\ntarget = path:C:\\c.exe\n",
        );
        let target = TileTarget::Path("C:\\new.exe".to_owned());
        let (id, operations) =
            pin_to_bar(&store, &target, None, 1, &mut Counting(0), &[]).expect("pinned");
        let (next, _) = store.with_operations(&operations).expect("applies");
        let ids: Vec<&str> = next.pins().iter().map(|pin| pin.id.as_str()).collect();
        assert_eq!(ids, ["a", id.as_str(), "b", "c"]);
        let lines = next.line_texts();
        let order_of = |header: &str| {
            let at = lines.iter().position(|line| line == header).expect("kept");
            lines[at + 1].clone()
        };
        assert_eq!(order_of("[pin.a]"), "order = 1");
        assert_eq!(order_of(&format!("[pin.{id}]")), "order = 2");
        assert_eq!(order_of("[pin.c]"), "order = 4");
    }

    #[test]
    fn a_hand_written_order_with_gaps_keeps_its_sequence_around_a_new_pin() {
        let store = store_from_text(
            "[pin.a]\norder = 1\ntarget = path:C:\\a.exe\n[pin.b]\norder = 5\ntarget = path:C:\\b.exe\n\
             [pin.c]\norder = 9\ntarget = path:C:\\c.exe\n",
        );
        let target = TileTarget::Path("C:\\new.exe".to_owned());
        let (id, operations) =
            pin_to_bar(&store, &target, None, 2, &mut Counting(0), &[]).expect("pinned");
        let (next, _) = store.with_operations(&operations).expect("applies");
        let ids: Vec<&str> = next.pins().iter().map(|pin| pin.id.as_str()).collect();
        assert_eq!(ids, ["a", "b", id.as_str(), "c"]);
        assert_eq!(pinned_id(&next, &TileTarget::Path("c:\\NEW.exe".to_owned()), &same_target_text), Some(id));
        assert_eq!(pinned_id(&next, &TileTarget::Path("C:\\other.exe".to_owned()), &same_target_text), None);
    }

    #[test]
    fn a_pin_from_the_menu_commits_and_then_trusts_and_a_hand_written_one_of_the_same_target_asks() {
        let target = TileTarget::Path("C:\\Tools\\tool.exe".to_owned());
        let store = store_from_text("");
        let (id, steps) =
            pin_from_menu(&store, (&target, None), 0, (&mut Counting(0), &[]), &same_target_text).expect("pinned");
        // Carried out in order, as the bar does.
        let (mut pinned, mut trust) = (store_from_text(""), TrustFile::default());
        for step in steps {
            match step {
                PinStep::Commit(operations) => pinned = pinned.with_operations(&operations).expect("applies").0,
                PinStep::Trust(entries) => entries.iter().for_each(|(record, print)| trust.trust(record, print)),
            }
        }
        let trusted = |record: &str, print: &str| trust.trusts(record, print);
        assert!(untrusted_pin(pinned.pins(), &id, &target, &trusted).is_none(), "made from the menu: no ask");
        let by_hand = store_from_text("[pin.h]\norder = 1\ntarget = path:C:\\Tools\\tool.exe\n");
        assert!(untrusted_pin(by_hand.pins(), "h", &target, &trusted).is_some(), "written by hand: it asks");
        assert!(
            pin_from_menu(&by_hand, (&target, None), 0, (&mut Counting(0), &[]), &same_target_text).is_none(),
            "never a second pin of it"
        );
    }

    #[test]
    fn retargeting_a_pin_changes_its_target_alone_in_one_step_trusted_as_one_made_from_the_menu() {
        use super::retarget_record;
        use crate::config::start::{AppIconTarget, TileIcon, app_icon_for};
        use crate::config::{
            History, SettingsSession, SettingsStore, Step, StepDirection, made_pin_trust, plan_step, resolve_start_layout,
        };
        const PROGRAM: &str = "C:\\Tools\\ArtCraft\\artcraft.exe";
        const OLD: &str = "{6D809377}\\ArtCraft\\ArtCraft.exe";
        let text = format!(
            "[pin.a]\norder = 1\ntarget = app:{OLD}\ntarget_path = {PROGRAM}\nlabel = Mine\nicon = letters:ac\n\n\
             [app_icon.i]\ntarget = app:{OLD}\nicon = glyph:bolt\n\n\
             [page.p]\norder = 1\n\n\
             [tile.t]\nparent = page.p\norder = 1\ntarget = app:{OLD}\ntarget_path = {PROGRAM}\n"
        );
        let store = SettingsStore::from_bytes(Some(text.as_bytes()), &mut Vec::new()).expect("decodes");
        let before = store.pins()[0].clone();
        let mut session = SettingsSession::new(store, Some(text.as_bytes().to_vec()), true);
        let target = TileTarget::App("ArtCraft.Desktop.2".to_owned());
        let operations =
            retarget_record(session.store(), "pin.a", (&before.target, &target), PROGRAM, (&mut Counting(0), &[]));
        let chosen = |session: &SettingsSession, name: &str| {
            let icons = session.store().start().app_icons();
            app_icon_for(icons, &AppIconTarget::App(name.to_owned())).map(|icon| (icon.record.clone(), icon.icon.clone()))
        };
        let bolt = TileIcon::Glyph("bolt".to_owned());
        let stale_tile_icon = |session: &SettingsSession| {
            let layout = resolve_start_layout(session.store().start(), &[]);
            layout.tiles().next().and_then(|tile| tile.appearance.icon.clone())
        };
        let mut committed = session.commit_operations(&operations, None).expect("commits");
        let mut history: History<String> = History::new();
        let changes = std::mem::take(&mut committed.changes);
        history.record(Step { label: "Update pin".to_owned(), changes });
        let after = &session.store().pins()[0];
        assert_eq!(after.target, target);
        assert_eq!(after.target_path.as_deref(), Some(PROGRAM));
        assert_eq!((&after.label, &after.appearance), (&before.label, &before.appearance), "its label and icon stay");
        assert_eq!(made_pin_trust(session.store().pins(), "a").len(), 1, "trusted at what it runs, as made");
        let copy = chosen(&session, "ArtCraft.Desktop.2").expect("the new app has the picture");
        assert_eq!(copy.1, bolt, "the same picture");
        assert_ne!(copy.0, "app_icon.i", "as a copy");
        assert_eq!(chosen(&session, OLD), Some(("app_icon.i".to_owned(), bolt.clone())), "the old one stays");
        assert_eq!(stale_tile_icon(&session), Some(bolt.clone()), "a tile still on the old app keeps its icon");
        let step = history.take_undo().expect("one step");
        assert!(!history.can_undo(), "only one");
        let plan = plan_step(&step, session.store(), StepDirection::Undo);
        session.commit_operations(&plan.operations, None).expect("undoes");
        assert_eq!(session.store().pins()[0], before, "undo puts it back whole");
        assert_eq!(chosen(&session, "ArtCraft.Desktop.2"), None, "and takes the copy away");
        assert_eq!(chosen(&session, OLD), Some(("app_icon.i".to_owned(), bolt)));
        assert_eq!(session.store().start().app_icons().len(), 1);
    }

    #[test]
    fn an_icon_chosen_for_the_new_app_stays_and_nothing_is_copied() {
        use super::retarget_record;
        let store = store_from_text(
            "[app_icon.old]\ntarget = app:Old!App\nicon = glyph:bolt\n\
             [app_icon.new]\ntarget = app:New!App\nicon = letters:N\n",
        );
        let (from, to) = (TileTarget::App("Old!App".to_owned()), TileTarget::App("New!App".to_owned()));
        let operations = retarget_record(&store, "tile.t", (&from, &to), "C:\\x.exe", (&mut Counting(0), &[]));
        assert!(operations.iter().all(|operation| operation.subject() == "tile.t"), "{operations:?}");
    }

    #[test]
    fn unpinning_removes_the_record_and_renumbers_the_rest() {
        let store = store_from_text(
            "[pin.a]\norder = 1\ntarget = path:C:\\a.exe\n[pin.b]\norder = 2\ntarget = path:C:\\b.exe\n\
             [pin.c]\norder = 3\ntarget = path:C:\\c.exe\n",
        );
        let operations = unpin_from_bar(&store, "a");
        let order = |section: &str, value: &str| StoreOperation::SetKey {
            section: section.to_owned(),
            key: "order".to_owned(),
            value: value.to_owned(),
        };
        assert_eq!(
            operations,
            [
                StoreOperation::RemoveRecord {
                    section: "pin.a".to_owned()
                },
                order("pin.b", "1"),
                order("pin.c", "2"),
            ]
        );
        let (next, _) = store.with_operations(&operations).expect("applies");
        let pins: Vec<&str> = next.pins().iter().map(|pin| pin.id.as_str()).collect();
        assert_eq!(pins, ["b", "c"]);
        let lines = next.line_texts();
        let order_of = |header: &str| {
            let at = lines.iter().position(|line| line == header).expect("kept");
            lines[at + 1].clone()
        };
        assert_eq!(order_of("[pin.b]"), "order = 1");
        assert_eq!(order_of("[pin.c]"), "order = 2");
        assert!(!lines.iter().any(|line| line == "[pin.a]"));
    }
}
