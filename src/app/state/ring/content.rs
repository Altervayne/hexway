//! What a ring shows: a face per slot up to the last one the person filled, an
//! empty slot keeping its place, or the one item that asks for items.

// -- Crate Imports --
use crate::app::state::AppState;
use crate::app::state::hive_words::SUGGESTED_NAME;
use crate::app::state::routines::plan::action_named;
use crate::config::{RingContent, RingItem, RingRecords, RingTarget, TileTarget};
use crate::locale::Catalog;
use crate::ring::{Leaf, Slot};
use crate::ui::copy::{builtin_name, routine_name};
use crate::ui::{RingFace, choose_ring_items, ring_face, second_ring_face};

/// Where the one cell of an empty ring sits: to the right of the hub.
const EMPTY_FROM: f64 = 90.0;

/// A ring's slots, and what each shows.
#[derive(Clone, Debug)]
pub(super) struct RingItems {
    pub(super) faces: Vec<Option<RingFace>>,
    pub(super) slots: Vec<Slot>,
    /// The first slot's angle, degrees clockwise from up.
    pub(super) from: f64,
}

impl RingItems {
    /// The items of `records`, each shown as `face_of` says.
    pub(super) fn of(records: &RingRecords, catalog: &Catalog, face_of: impl Fn(&RingItem) -> RingFace) -> RingItems {
        let items = records.items();
        let Some(last) = items.iter().map(|item| item.slot).max() else {
            return RingItems {
                faces: vec![Some(choose_ring_items(catalog))],
                slots: vec![Slot::Leaf(Leaf::Ready)],
                from: EMPTY_FROM,
            };
        };
        let faces: Vec<Option<RingFace>> =
            (1..=last).map(|slot| items.iter().find(|item| item.slot == slot).map(&face_of)).collect();
        let slots = faces.iter().map(|face| Slot::Leaf(if face.is_some() { Leaf::Ready } else { Leaf::Empty })).collect();
        RingItems { faces, slots, from: 0.0 }
    }
}

/// A target as text when nothing names it better: the last part of a path or
/// a name, after its kind.
fn plain_name(target: &RingTarget) -> String {
    let text = target.to_text();
    let rest = text.split_once(':').map_or(text.as_str(), |(_, rest)| rest);
    rest.trim_end_matches(['\\', '/']).rsplit(['\\', '/']).next().unwrap_or(rest).to_owned()
}

impl AppState {
    /// The person's ring as it stands.
    pub(super) fn ring_items(&self) -> RingItems {
        RingItems::of(self.settings.session.store().ring(), self.catalog(), |item| self.ring_item_face(item))
    }

    fn ring_item_face(&self, item: &RingItem) -> RingFace {
        match &item.content {
            RingContent::Second { name, .. } => second_ring_face(name.clone()),
            RingContent::Pick(pick) => {
                let named = || pick.target.as_ref().map_or_else(String::new, |target| self.ring_target_name(target));
                let action = match &pick.target {
                    Some(RingTarget::Tile(TileTarget::Builtin(token))) => action_named(token),
                    _ => None,
                };
                ring_face(pick.label.clone().unwrap_or_else(named), pick.target.as_ref(), action)
            }
        }
    }

    fn ring_target_name(&self, target: &RingTarget) -> String {
        let catalog = self.catalog();
        let start = self.settings.session.store().start();
        let known = match target {
            RingTarget::Hive(id) => self.hive_named(id).map(|hive| hive.name_or(catalog.text(SUGGESTED_NAME)).to_owned()),
            RingTarget::Tile(TileTarget::Builtin(token)) => builtin_name(token).map(|name| catalog.text(name).to_owned()),
            RingTarget::Tile(TileTarget::Command(id)) => {
                start.commands().iter().find(|command| command.id == *id).map(|command| command.name.clone())
            }
            RingTarget::Tile(TileTarget::Routine(id)) => {
                start.routines().iter().find(|routine| routine.id == *id).map(|routine| routine_name(&routine.name, catalog))
            }
            RingTarget::Tile(TileTarget::App(name)) => {
                self.windows.lookup.app_named(name).map(|app| app.display_name.clone())
            }
            RingTarget::Tile(_) => None,
        };
        known.unwrap_or_else(|| plain_name(target))
    }
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::{RingItems, plain_name};
    use crate::config::{RingTarget, TileTarget, store_from_text};
    use crate::locale::Catalog;
    use crate::ring::{Leaf, Slot};
    use crate::ui::ring_face;

    fn items(text: &str) -> RingItems {
        let store = store_from_text(text);
        RingItems::of(store.ring(), Catalog::english(), |item| ring_face(item.id.clone(), None, None))
    }

    #[test]
    fn a_ring_with_nothing_in_it_asks_for_items_to_the_right_of_the_hub() {
        let empty = items("");
        assert_eq!((empty.slots.as_slice(), empty.from), ([Slot::Leaf(Leaf::Ready)].as_slice(), 90.0));
        assert_eq!(empty.faces[0].as_ref().map(|face| face.name.as_str()), Some("Choose items"));
    }

    #[test]
    fn slots_run_to_the_last_one_filled_and_an_empty_one_keeps_its_place() {
        let ring = items(
            "[ring_item.b]\nslot = 4\ntarget = builtin:lock\n[ring_item.a]\nslot = 1\ntarget = builtin:snip\n\
             [ring_item.c]\nslot = 2\nname = More\n[ring_inner.c.d]\nslot = 1\ntarget = builtin:lock\n",
        );
        let names: Vec<Option<&str>> = ring.faces.iter().map(|face| face.as_ref().map(|face| face.name.as_str())).collect();
        assert_eq!(names, [Some("a"), Some("c"), None, Some("b")]);
        let ready = Slot::Leaf(Leaf::Ready);
        assert_eq!(ring.slots, [ready.clone(), ready.clone(), Slot::Leaf(Leaf::Empty), ready]);
        assert_eq!(ring.from, 0.0);
    }

    #[test]
    fn an_unnamed_target_reads_as_its_last_part() {
        let tile = |target| plain_name(&RingTarget::Tile(target));
        assert_eq!(tile(TileTarget::Path(r"C:\Work\Plans\".to_owned())), "Plans");
        assert_eq!(tile(TileTarget::Path("C:".to_owned())), "C:");
        assert_eq!(tile(TileTarget::Launcher("launcher.terminal".to_owned())), "launcher.terminal");
        assert_eq!(plain_name(&RingTarget::Hive("work".to_owned())), "hive.work");
    }
}
