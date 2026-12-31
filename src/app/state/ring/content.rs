//! What a ring shows: a face per slot up to the last one the person filled, an
//! empty slot keeping its place, or the one item that asks for items. A second
//! ring's items follow the same rules, after the one that goes back. An item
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
use crate::ui::copy::{NOT_ADDED_SHORT, not_added_reason};
use crate::ui::{
    RingFace, RingIcon, TileGlyph, button_face, choose_ring_items, ring_back, ring_face, ring_icon_requests,
    second_ring_face,
};

/// Where the one cell of an empty ring sits: to the right of the hub.
const EMPTY_FROM: f64 = 90.0;

/// The imagery job key the ring's path probes travel under.
const PATH_PROBES: u64 = 4;

/// What each slot shows, an empty one nothing.
#[derive(Clone, Debug, PartialEq)]
pub(super) struct RingFaces {
    pub(super) first: Vec<Option<RingFace>>,
    /// The second ring each slot of the first opens, the way back first;
    /// empty for a slot that opens none.
    pub(super) second: Vec<Vec<Option<RingFace>>>,
}

impl RingFaces {
    /// The faces of the second ring `parent` opens, or of the first ring.
    pub(super) fn shown(&self, parent: Option<usize>) -> &[Option<RingFace>] {
        match parent {
            Some(parent) => self.second.get(parent).map_or(&[], Vec::as_slice),
            None => &self.first,
        }
    }

    /// The name of the item `parent`.
    pub(super) fn name(&self, parent: Option<usize>) -> Option<&str> {
        self.first.get(parent?)?.as_ref().map(|face| face.name.as_str())
    }
}

/// What changed when an open ring took its items afresh.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Shown {
    Same,
    /// Only a ring that is not drawn now.
    OutOfSight,
    /// The ring in use.
    InSight,
}

/// Whether `faces` draw one of the pictures `settled` at `scale`.
fn draws_any(faces: &[Option<RingFace>], settled: &[u64], scale: DpiScale) -> bool {
    ring_icon_requests(faces, scale).iter().any(|request| settled.contains(&request.key))
}

/// A ring's slots, and what each shows.
#[derive(Clone, Debug)]
pub(super) struct RingItems {
    pub(super) faces: RingFaces,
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
    /// The slot picked, of the ring in use, while its item runs.
    pub(super) picked: Option<usize>,
}

impl RingItems {
    /// The items of `records`, each shown as `face_of` says. One whose face
    /// says why it cannot run is never picked.
    pub(super) fn of(records: &RingRecords, catalog: &Catalog, face_of: impl Fn(&RingItem) -> RingFace) -> RingItems {
        let items = records.items();
        if items.is_empty() {
            return RingItems {
                faces: RingFaces { first: vec![Some(choose_ring_items(catalog))], second: vec![Vec::new()] },
                slots: vec![Slot::Leaf(Leaf::Ready)],
                from: EMPTY_FROM,
            };
        }
        let leaf_of = |face: &Option<RingFace>| match face {
            None => Leaf::Empty,
            Some(face) if face.why.is_some() => Leaf::Off,
            Some(_) => Leaf::Ready,
        };
        let mut faces = RingFaces { first: Vec::new(), second: Vec::new() };
        let mut slots = Vec::new();
        for item in by_slot(items, records.count(None)) {
            let face = item.map(&face_of);
            let (slot, second) = match item.map(|item| &item.content) {
                Some(RingContent::Second { items, .. }) => {
                    let count = records.count(item.map(|item| item.id.as_str()));
                    let inner: Vec<Option<RingFace>> = by_slot(items, count).map(|item| item.map(&face_of)).collect();
                    let leaves = inner.iter().map(leaf_of).collect();
                    (Slot::Second(leaves), std::iter::once(Some(ring_back(catalog))).chain(inner).collect())
                }
                Some(RingContent::Pick(_)) | None => (Slot::Leaf(leaf_of(&face)), Vec::new()),
            };
            slots.push(slot);
            faces.first.push(face);
            faces.second.push(second);
        }
        RingItems { faces, slots, from: 0.0 }
    }
}

/// The item of each of a ring's `count` slots.
pub(super) fn by_slot(items: &[RingItem], count: u8) -> impl Iterator<Item = Option<&RingItem>> {
    (1..=count).map(|slot| items.iter().find(|item| item.slot == slot))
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
            not_added: self.modules.others(),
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
        self.ring_target_face((pick.target.as_ref(), pick.label.as_deref(), pick.target_path.as_deref()), known)
    }

    /// How an item opening `target`, called `label` and falling back to
    /// `target_path`, shows.
    pub(super) fn ring_target_face(
        &self,
        (target, label, target_path): (Option<&RingTarget>, Option<&str>, Option<&str>),
        known: &Known<'_>,
    ) -> RingFace {
        let catalog = self.catalog();
        let named = || label.map_or_else(|| known.name_of(target, catalog), str::to_owned);
        let mut face = match target {
            Some(RingTarget::Tile(tile @ (TileTarget::App(_) | TileTarget::Path(_)))) => {
                let stored = (label, tile, target_path);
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
        if let Some(logo) = known.logo_of(target) {
            face.icon = RingIcon::Logo(logo);
        }
        match known.state_of(target, target_path) {
            ItemState::Off(why) => face.why = Some(catalog.text(why).to_owned()),
            ItemState::NotAdded(module) => {
                face.why = Some(catalog.text(NOT_ADDED_SHORT).to_owned());
                face.tip_why = Some(not_added_reason(module).render(catalog));
            }
            ItemState::Ready | ItemState::NotKnown => {}
        }
        face
    }

    /// The ring just opened: have the workers look up what its items open and
    /// fetch their pictures.
    pub(super) fn look_up_ring_items(&mut self) {
        let Some(ring) = &self.ring.open else {
            return;
        };
        let picks = ring.subject.records.picks();
        let paths = paths_to_probe(picks.map(|(_, pick)| (pick.target.as_ref(), pick.target_path.as_deref())));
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

    /// Fetch the pictures of both rings, so a second one opens with its own.
    fn request_ring_pictures(&mut self) {
        let Some(ring) = &mut self.ring.open else {
            return;
        };
        let scale = DpiScale::from_dots_per_inch(ring.dpi);
        let wanted: Vec<_> = ring.steering.every_ring().flat_map(|faces| ring_icon_requests(faces, scale)).collect();
        ring.subject.pictures = wanted.iter().map(|request| request.key).collect();
        self.request_icons(wanted);
    }

    /// The apps, the programs' names or what a probe found changed: show the
    /// open ring's items as they stand now, in the same slots, drawing only
    /// when that shows.
    pub(in crate::app::state) fn refresh_ring(&mut self) {
        let Some(ring) = &self.ring.open else {
            return;
        };
        let items = self.ring_items(&ring.subject.records, &ring.subject.probed);
        let changed = self.ring.open.as_mut().map_or(Shown::Same, |ring| ring.steering.show(items));
        if changed != Shown::Same {
            self.request_ring_pictures();
        }
        if changed == Shown::InSight {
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
        let shown = self.ring.open.as_ref().is_some_and(|ring| {
            draws_any(ring.steering.shown_faces(), settled, DpiScale::from_dots_per_inch(ring.dpi))
        });
        if shown {
            self.draw_ring();
        }
    }
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::{RingItems, draws_any};
    use crate::render::DpiScale;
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
        assert_eq!(empty.faces.first[0].as_ref().map(|face| face.name.as_str()), Some("Choose items"));
    }

    #[test]
    fn slots_run_to_the_last_one_filled_and_an_empty_one_keeps_its_place() {
        let ring = items(
            "[ring_item.b]\nslot = 4\ntarget = builtin:lock\n[ring_item.a]\nslot = 1\ntarget = builtin:snip\n\
             [ring_item.c]\nslot = 2\nname = More\n[ring_inner.c.d]\nslot = 1\ntarget = builtin:lock\n",
        );
        let names: Vec<Option<&str>> = ring.faces.first.iter().map(|face| face.as_ref().map(|face| face.name.as_str())).collect();
        assert_eq!(names, [Some("a"), Some("c"), None, Some("b")]);
        let ready = Slot::Leaf(Leaf::Ready);
        assert_eq!(ring.slots, [ready.clone(), Slot::Second(vec![Leaf::Ready]), Slot::Leaf(Leaf::Empty), ready]);
        assert_eq!(ring.from, 0.0);
    }

    #[test]
    fn a_second_ring_goes_back_first_and_keeps_its_slots_as_the_first_does() {
        let store = store_from_text(
            "[ring_item.a]\nslot = 1\nname = More\n[ring_inner.a.x]\nslot = 1\ntarget = builtin:lock\n\
             [ring_inner.a.y]\nslot = 3\ntarget = builtin:lock\n[ring_item.b]\nslot = 2\nname = Bare\n",
        );
        let ring = RingItems::of(store.ring(), Catalog::english(), |item| {
            let why = (item.id == "y").then(|| "Not found".to_owned());
            crate::ui::RingFace { why, ..ring_face(item.id.clone(), None, None) }
        });
        assert_eq!(ring.slots, [Slot::Second(vec![Leaf::Ready, Leaf::Empty, Leaf::Off]), Slot::Second(Vec::new())]);
        let names = |second: &[Option<crate::ui::RingFace>]| -> Vec<Option<String>> {
            second.iter().map(|face| face.as_ref().map(|face| face.name.clone())).collect()
        };
        let text = |name: &str| Some(name.to_owned());
        assert_eq!(names(&ring.faces.second[0]), [text("Back"), text("x"), None, text("y")]);
        assert_eq!(names(&ring.faces.second[1]), [text("Back")], "with nothing in it, only the way back");
    }

    #[test]
    fn a_picture_that_landed_counts_only_on_the_faces_that_draw_it() {
        let target = crate::config::RingTarget::Tile(crate::config::TileTarget::App("Contoso.Notes".to_owned()));
        let (app, plain) = ([Some(ring_face("Notes".to_owned(), Some(&target), None))], [Some(ring_face("x".to_owned(), None, None))]);
        let scale = DpiScale::from_dots_per_inch(96);
        let key = crate::ui::ring_icon_requests(&app, scale)[0].key;
        assert!(draws_any(&app, &[1, key], scale));
        assert!(!draws_any(&plain, &[1, key], scale) && !draws_any(&app, &[key.wrapping_add(1)], scale));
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
