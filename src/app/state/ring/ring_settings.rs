//! The Quick ring page in the application: what it shows of the ring, what an
//! item can be made of, and its changes, each one step of the settings
//! history. An item added here is trusted by that act, on its own record
//! alone; no other change of the ring touches trust. What a picked path opens
//! goes the same way as anything from the sheet.

// -- Crate Imports --
use super::content::by_slot;
use super::resolve::{ItemState, Known};
use crate::app::state::AppState;
use crate::app::state::setup::{PathUse, SIDE_BUILTINS};
use crate::config::{
    RingContent, RingEdit, RingItem, RingPick, RingRecords, RingRefusal, RingSpot, RingTarget, SNAP_BUILTINS, SettingsStore,
    StoreOperation, TileTarget, carried_ring_trust, made_ring_trust, ring_edit, ring_record, suggested_set,
};
use crate::locale::TextKey;
use crate::platform::InstalledApp;
use crate::ui::copy::Phrase;
use crate::ui::settings_copy as copy;
use crate::ui::{Page, RingAction, RingFace, RingKind, RingLine, RingOffer, RingPageModel, SettingsView, second_ring_face};

/// Why an action that ends the session is not added.
pub(super) const ENDS_SESSION: TextKey = TextKey::new("start.side.ends_session");

/// The changes that add each thing an item can be made of: the person's quick
/// commands, routines and hives, the screen tools, Hexway's actions, then the
/// apps. Only an app keeps a name of its own, to be told by once it is gone.
pub(super) fn offered_adds(store: &SettingsStore, apps: &[InstalledApp]) -> Vec<RingEdit> {
    let add = |target: RingTarget| RingEdit::Add { target, label: String::new(), target_path: None };
    let tile = |target: TileTarget| add(RingTarget::Tile(target));
    let builtin = |token: &str| tile(TileTarget::Builtin(token.to_owned()));
    let records = store.start();
    let is_tool = |token: &str| RingKind::of(Some(&RingTarget::Tile(TileTarget::Builtin(token.to_owned())))) == RingKind::ScreenTool;
    let (tools, actions): (Vec<&str>, Vec<&str>) = SIDE_BUILTINS.into_iter().partition(|token| is_tool(token));
    // "Snip", then its modes, then the other tools.
    let tools = tools[..1].iter().chain(SNAP_BUILTINS.iter()).chain(&tools[1..]);
    let mut adds: Vec<RingEdit> = records.commands().iter().map(|command| tile(TileTarget::Command(command.id.clone()))).collect();
    adds.extend(records.routines().iter().map(|routine| tile(TileTarget::Routine(routine.id.clone()))));
    adds.extend(store.hives().iter().map(|hive| add(RingTarget::Hive(hive.id.clone()))));
    adds.extend(tools.map(|token| builtin(token)));
    adds.extend(actions.into_iter().map(builtin));
    adds.extend(apps.iter().map(|app| RingEdit::Add {
        target: RingTarget::Tile(TileTarget::App(app.parsing_name.clone())),
        label: app.display_name.clone(),
        target_path: app.link_target.clone(),
    }));
    adds
}

/// The first ring's lines, or those of the second ring `parent` opens, by
/// slot, each shown as `face_of` says.
pub(super) fn ring_lines(
    ring: &RingRecords,
    parent: Option<&str>,
    face_of: &dyn Fn(&RingPick) -> RingFace,
) -> Vec<Option<RingLine>> {
    let line = |item: &RingItem| match &item.content {
        RingContent::Second { name, .. } => RingLine {
            id: item.id.clone(),
            face: second_ring_face(name.clone()),
            kind: RingKind::Second,
            inner: ring_lines(ring, Some(&item.id), face_of),
        },
        RingContent::Pick(pick) => RingLine {
            id: item.id.clone(),
            face: face_of(pick),
            kind: RingKind::of(pick.target.as_ref()),
            inner: Vec::new(),
        },
    };
    let items = ring.ring(parent).unwrap_or_default();
    by_slot(items, ring.count(parent)).map(|item| item.map(line)).collect()
}

/// Whether this PC runs the Hexway action `token`.
pub(super) fn runs_here(known: &Known<'_>, token: &str) -> bool {
    let target = RingTarget::Tile(TileTarget::Builtin(token.to_owned()));
    !matches!(known.state_of(Some(&target), None), ItemState::Off(_) | ItemState::NotAdded(_))
}

/// What an item opens, its label and its program.
type Opened<'a> = (&'a RingTarget, Option<&'a str>, Option<&'a str>);

/// The offers of `adds`, each shown as `face_of` its target, label and
/// program says. What cannot run now is not offered.
pub(super) fn offers_of(adds: Vec<RingEdit>, face_of: &dyn Fn(Opened<'_>) -> RingFace) -> Vec<RingOffer> {
    let offer = |add: RingEdit| {
        let RingEdit::Add { target, label, target_path } = &add else {
            return None;
        };
        let label = Some(label.as_str()).filter(|label| !label.is_empty());
        let (face, kind) = (face_of((target, label, target_path.as_deref())), RingKind::of(Some(target)));
        face.why.is_none().then_some(RingOffer { face, kind, add })
    };
    adds.into_iter().filter_map(offer).collect()
}

/// What the page's changes reach in the application.
pub(super) trait RingDesk {
    fn store(&self) -> &SettingsStore;
    /// The operations of `edit` on the first ring or on the one `parent`
    /// opens, with the id it makes or changes.
    fn change(&mut self, parent: Option<&str>, edit: RingEdit) -> Result<(Vec<StoreOperation>, String), RingRefusal>;
    /// Make `operations` one step. Returns its serial when it can be undone.
    fn commit(&mut self, operations: Vec<StoreOperation>) -> Option<u64>;
    fn trust(&mut self, entries: Vec<(String, String)>);
    /// Trust `entries` until Hexway ends, as "Run once" does.
    fn trust_for_session(&mut self, entries: Vec<(String, String)>);
    /// Whether `record` is trusted at `print` on this machine.
    fn trusts(&self, record: &str, print: &str) -> bool;
    /// Whether "Run once" trusted `record` at `print`.
    fn trusts_for_session(&self, record: &str, print: &str) -> bool;
    fn work_on_view(&mut self, act: &mut dyn FnMut(&mut SettingsView));
    /// Say `words` in Settings, with the Undo of the step `undo`.
    fn say(&mut self, words: Phrase, undo: Option<u64>);
}

/// Make `edit` on the first ring, or on the second ring `parent` opens, as
/// one step, and say `said` with its Undo. An item that goes to another ring
/// keeps the trust it had, on the record it is now: what "Run once"
/// allowed stays for the session and is never saved.
pub(super) fn edit_ring(desk: &mut impl RingDesk, parent: Option<&str>, edit: RingEdit, said: Option<Phrase>) {
    let added = match &edit {
        RingEdit::At { add, .. } => add.as_ref(),
        edit => edit,
    };
    let (adds, seconds) = (matches!(added, RingEdit::Add { .. }), matches!(added, RingEdit::AddSecond { .. }));
    let moved = match &edit {
        RingEdit::Transfer { id, to, .. } => Some((desk.store().ring().clone(), ring_record(parent, id), to.clone())),
        _ => None,
    };
    let (operations, id) = match desk.change(parent, edit) {
        Ok(change) => change,
        Err(refusal) => {
            let words = match refusal {
                RingRefusal::Full => copy::RING_FULL,
                RingRefusal::EndsSession => ENDS_SESSION,
                RingRefusal::TooDeep => copy::RING_DEEP,
                RingRefusal::Unchanged => return,
            };
            return desk.say(Phrase::new(words), None);
        }
    };
    let serial = desk.commit(operations);
    if let Some((before, old, to)) = moved {
        let new = ring_record(to.as_deref(), &id);
        let after = desk.store().ring();
        let saved = carried_ring_trust(&before, &old, after, &new, &|record, print| desk.trusts(record, print));
        let session = carried_ring_trust(&before, &old, after, &new, &|record, print| desk.trusts_for_session(record, print));
        desk.trust_for_session(session);
        desk.trust(saved);
    } else if adds {
        let made = made_ring_trust(desk.store().ring(), &ring_record(parent, &id));
        desk.trust(made);
    } else if seconds && desk.store().ring().ring(Some(&id)).is_some() {
        desk.work_on_view(&mut |view| view.show_second_ring(&id));
    }
    if let (Some(said), Some(serial)) = (said, serial) {
        desk.say(said, Some(serial));
    }
}

/// Add `path`, picked for the first ring or for the second ring `parent`
/// opens, at `spot`. That ring gone meanwhile, nothing is added.
pub(super) fn add_path_to_ring(desk: &mut impl RingDesk, parent: Option<&str>, spot: RingSpot, path: String) {
    if desk.store().ring().ring(parent).is_none() {
        return desk.say(Phrase::new(copy::RING_GONE), None);
    }
    desk.work_on_view(&mut |view| {
        if view.ring_shown() == parent {
            view.ring_item_added();
        }
    });
    let target = RingTarget::Tile(TileTarget::Path(path));
    let add = RingEdit::Add { target, label: String::new(), target_path: None };
    let edit = match spot {
        RingSpot::Free => add,
        spot => RingEdit::At { spot, add: Box::new(add) },
    };
    edit_ring(desk, parent, edit, None);
}

impl RingDesk for AppState {
    fn store(&self) -> &SettingsStore {
        self.settings.session.store()
    }

    fn change(&mut self, parent: Option<&str>, edit: RingEdit) -> Result<(Vec<StoreOperation>, String), RingRefusal> {
        let held = self.held_ids();
        ring_edit(self.settings.session.store(), parent, edit, &mut self.record_ids, &held)
    }

    fn commit(&mut self, operations: Vec<StoreOperation>) -> Option<u64> {
        self.commit_settings_change(Phrase::new(copy::STEP_RING_ITEMS), operations, None, None)
    }

    fn trust(&mut self, entries: Vec<(String, String)>) {
        self.trust_made_pin(entries);
    }

    fn trust_for_session(&mut self, entries: Vec<(String, String)>) {
        for (record, fingerprint) in entries {
            self.runs.session_trust.trust(&record, &fingerprint);
        }
    }

    fn trusts(&self, record: &str, print: &str) -> bool {
        self.runs.trust.trusts(record, print)
    }

    fn trusts_for_session(&self, record: &str, print: &str) -> bool {
        self.runs.session_trust.trusts(record, print)
    }

    fn work_on_view(&mut self, act: &mut dyn FnMut(&mut SettingsView)) {
        self.with_view(act);
    }

    fn say(&mut self, words: Phrase, undo: Option<u64>) {
        match undo {
            Some(serial) => self.announce_with_undo(words, serial),
            None => self.announce_in_settings(words, None),
        }
    }
}

impl AppState {
    /// The Quick ring page's part of the settings model. What an item can be
    /// made of is worked out only while the page's sheet is open.
    pub(in crate::app::state) fn ring_page_model(&self) -> RingPageModel {
        let known = self.known_to_ring(&[]);
        let lines = ring_lines(self.settings.session.store().ring(), None, &|pick| self.ring_pick_face(pick, &known));
        let open = self.settings_app.instance.as_ref().is_some_and(|instance| instance.view.ring_sheet_open());
        RingPageModel::new(lines, if open { self.ring_offers() } else { Vec::new() })
    }

    fn ring_offers(&self) -> Vec<RingOffer> {
        let known = self.known_to_ring(&[]);
        let face_of = |(target, label, path): Opened<'_>| self.ring_target_face((Some(target), label, path), &known);
        offers_of(offered_adds(known.store, self.apps.list()), &face_of)
    }

    /// Open Settings on the ring's items.
    pub(super) fn open_ring_settings(&mut self) {
        self.open_settings_on(Page::QuickRing);
        if let Some(instance) = self.settings_app.instance.as_mut() {
            instance.view.show_ring_items();
        }
    }

    /// Carry out what the Quick ring page asks.
    pub(in crate::app::state) fn act_on_ring_action(&mut self, action: RingAction) {
        match action {
            RingAction::Edit { parent, edit, said } => edit_ring(self, parent.as_deref(), edit, said),
            RingAction::Suggest => self.suggest_ring(),
            RingAction::Offer => {
                self.refresh_stale_app_list();
                let offers = self.ring_offers();
                self.with_view(|view| view.set_ring_offers(offers));
            }
            RingAction::PickPath { parent, spot, kind } => self.pick_path_for(PathUse::RingItem { parent, spot }, kind),
            RingAction::SayFull => self.say(Phrase::new(copy::RING_FULL), None),
        }
    }

    /// Add `path`, picked from the page's sheet.
    pub(in crate::app::state) fn add_path_to_ring(&mut self, parent: Option<&str>, spot: RingSpot, path: String) {
        add_path_to_ring(self, parent, spot, path);
    }

    /// Write the suggested set, of what this PC runs, into the empty ring.
    fn suggest_ring(&mut self) {
        let held = self.held_ids();
        let name = self.catalog().text(copy::RING_CAPTURE);
        let known = self.known_to_ring(&[]);
        let here: Vec<&str> = SIDE_BUILTINS.into_iter().chain(SNAP_BUILTINS).filter(|token| runs_here(&known, token)).collect();
        let store = self.settings.session.store();
        let available = |token: &str| here.contains(&token);
        let Ok(operations) = suggested_set(store, name, &available, &mut self.record_ids, &held) else {
            return;
        };
        self.commit_settings_change(Phrase::new(copy::STEP_RING_ITEMS), operations, None, None);
    }
}
