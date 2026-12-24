//! What a ring shows: a face per slot up to the last one the person filled, an
//! empty slot keeping its place, or the one item that asks for items. An item
//! that cannot run keeps its slot, with why. What the ring needs looked up is
//! asked of the workers once it is open, and it shows what they answer as it
//! lands.

// -- Crate Imports --
use super::resolve::{ItemState, Known, paths_to_probe, unnamed_app};
use crate::app::state::AppState;
use crate::app::state::imagery::Priority;
use crate::app::state::imagery_work::{ImageryJob, ImageryWork};
use crate::app::state::routines::plan::action_named;
use crate::app::state::start_input::merge_probes;
use crate::config::{RingContent, RingItem, RingPick, RingRecords, RingTarget, TileTarget};
use crate::locale::Catalog;
use crate::platform::PathPresence;
use crate::render::DpiScale;
use crate::ring::{Leaf, Slot};
use crate::ui::{
    RingFace, RingIcon, TileGlyph, button_face, choose_ring_items, ring_face, ring_icon_requests, second_ring_face,
};

/// Where the one cell of an empty ring sits: to the right of the hub.
const EMPTY_FROM: f64 = 90.0;

/// The imagery job key the ring's path probes travel under.
const PATH_PROBES: u64 = 4;

/// A ring's slots, and what each shows.
#[derive(Clone, Debug)]
pub(super) struct RingItems {
    pub(super) faces: Vec<Option<RingFace>>,
    pub(super) slots: Vec<Slot>,
    /// The first slot's angle, degrees clockwise from up.
    pub(super) from: f64,
}

/// What an open ring was opened on, and what was looked up for it since.
#[derive(Debug, Default)]
pub(super) struct RingSubject {
    /// The person's items as they stood when it opened.
    pub(super) records: RingRecords,
    /// What probes found of the items' paths.
    pub(super) probed: Vec<(String, PathPresence)>,
    /// The keys of the pictures it draws.
    pub(super) pictures: Vec<u64>,
    /// The slot picked, while its item runs.
    pub(super) picked: Option<usize>,
}

impl RingItems {
    /// The items of `records`, each shown as `face_of` says. One whose face
    /// says why it cannot run is never picked.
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
        let leaf_of = |face: &Option<RingFace>| match face {
            None => Leaf::Empty,
            Some(face) if face.why.is_some() => Leaf::Off,
            Some(_) => Leaf::Ready,
        };
        let slots = faces.iter().map(|face| Slot::Leaf(leaf_of(face))).collect();
        RingItems { faces, slots, from: 0.0 }
    }
}

impl AppState {
    /// What is held now about the things items open, `probed` being what the
    /// ring's probes found.
    pub(super) fn known_to_ring<'a>(&'a self, probed: &'a [(String, PathPresence)]) -> Known<'a> {
        Known {
            store: self.settings.session.store(),
            launchers: &self.settings.effective.launcher.entries,
            lookup: &self.windows.lookup,
            apps_known: self.apps.is_known(),
            probed,
            sessions: self.account_view().sessions,
        }
    }

    /// The items of `records` as they stand, `probed` being what the ring's
    /// probes found.
    pub(super) fn ring_items(&self, records: &RingRecords, probed: &[(String, PathPresence)]) -> RingItems {
        let known = self.known_to_ring(probed);
        RingItems::of(records, self.catalog(), |item| match &item.content {
            RingContent::Second { name, .. } => second_ring_face(name.clone()),
            RingContent::Pick(pick) => self.ring_pick_face(pick, &known),
        })
    }

    /// How `pick` shows: an app as a pin of it does, anything else by its own
    /// name and its kind's glyph.
    pub(super) fn ring_pick_face(&self, pick: &RingPick, known: &Known<'_>) -> RingFace {
        let catalog = self.catalog();
        let target = pick.target.as_ref();
        let named = || pick.label.clone().unwrap_or_else(|| known.name_of(target, catalog));
        let mut face = match target {
            Some(RingTarget::Tile(tile @ (TileTarget::App(_) | TileTarget::Path(_)))) => {
                let stored = (pick.label.as_deref(), tile, pick.target_path.as_deref());
                let (name, icon) = self.stored_face(stored, |shown| match tile {
                    TileTarget::App(_) => unnamed_app(shown, catalog),
                    _ => known.name_of(target, catalog),
                });
                let face = ring_face(name, target, None);
                let icons = self.settings.session.store().start().app_icons();
                match button_face(icons, Some(icon.clone())) {
                    (Some(shown), _) => RingFace { icon: RingIcon::Picture(shown), ..face },
                    (None, Some(TileGlyph::Glyph(glyph))) => RingFace { icon: RingIcon::Glyph(glyph), ..face },
                    (None, _) => RingFace { icon: RingIcon::Picture(icon), ..face },
                }
            }
            Some(RingTarget::Tile(TileTarget::Builtin(token))) => ring_face(named(), target, action_named(token)),
            _ => ring_face(named(), target, None),
        };
        if let ItemState::Off(why) = known.state_of(target, pick.target_path.as_deref()) {
            face.why = Some(catalog.text(why).to_owned());
        }
        face
    }

    /// The ring just opened: have the workers look up what its items open and
    /// fetch their pictures.
    pub(super) fn look_up_ring_items(&mut self) {
        let Some(ring) = &self.ring.open else {
            return;
        };
        let picks = ring.subject.records.items().iter().filter_map(|item| match &item.content {
            RingContent::Pick(pick) => Some((pick.target.as_ref(), pick.target_path.as_deref())),
            RingContent::Second { .. } => None,
        });
        let paths = paths_to_probe(picks);
        self.request_ring_pictures();
        self.refresh_stale_app_list();
        self.request_ring_probe(paths);
        self.request_program_names(false);
    }

    /// Ask whether each of `paths` is there, on the reads worker: a disk slow
    /// to wake never holds up what the pick launches.
    fn request_ring_probe(&mut self, paths: Vec<String>) {
        if paths.is_empty() {
            return;
        }
        let job = ImageryJob { key: PATH_PROBES, work: ImageryWork::ProbePaths { paths } };
        if !self.workers.imagery.as_mut().is_some_and(|imagery| imagery.ask(job, Priority::InView)) {
            eprintln!("hexway: the reads worker is not running; no item of the quick ring is looked up");
        }
    }

    fn request_ring_pictures(&mut self) {
        let Some(ring) = &mut self.ring.open else {
            return;
        };
        let wanted = ring_icon_requests(&ring.steering.faces, DpiScale::from_dots_per_inch(ring.dpi));
        ring.subject.pictures = wanted.iter().map(|request| request.key).collect();
        self.request_icons(wanted);
    }

    /// The apps, the programs' names or what a probe found changed: show the
    /// open ring's items as they stand now, in the same slots, drawing only
    /// what changed anything.
    pub(in crate::app::state) fn refresh_ring(&mut self) {
        let Some(ring) = &self.ring.open else {
            return;
        };
        let items = self.ring_items(&ring.subject.records, &ring.subject.probed);
        let changed = self.ring.open.as_mut().is_some_and(|ring| ring.steering.show(items));
        if changed {
            self.request_ring_pictures();
            self.draw_ring();
        }
    }

    /// Take what a probe found of the open ring's paths.
    pub(in crate::app::state) fn ring_paths_probed(&mut self, results: Vec<(String, PathPresence)>) {
        if let Some(ring) = &mut self.ring.open {
            merge_probes(&mut ring.subject.probed, results);
            self.refresh_ring();
        }
    }

    /// The pictures under `settled` landed, or never will: draw the open ring
    /// again when it shows one of them.
    pub(in crate::app::state) fn ring_pictures_settled(&mut self, settled: &[u64]) {
        if self.ring.pictures().iter().any(|key| settled.contains(key)) {
            self.draw_ring();
        }
    }
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::RingItems;
    use crate::config::store_from_text;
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
    fn an_item_that_cannot_run_keeps_its_slot_and_is_never_picked() {
        let store = store_from_text(
            "[ring_item.a]\nslot = 1\ntarget = builtin:lock\n[ring_item.b]\nslot = 2\ntarget = builtin:lock\n",
        );
        let ring = RingItems::of(store.ring(), Catalog::english(), |item| {
            let why = (item.id == "a").then(|| "Not found".to_owned());
            crate::ui::RingFace { why, ..ring_face(item.id.clone(), None, None) }
        });
        assert_eq!(ring.slots, [Slot::Leaf(Leaf::Off), Slot::Leaf(Leaf::Ready)]);
    }
}
