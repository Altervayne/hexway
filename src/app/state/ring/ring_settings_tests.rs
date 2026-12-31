//! What the Quick ring page is told of the ring, what it offers, and the
//! trust each kind of change leaves.

// -- Crate Imports --
use super::resolve::{ItemState, Known};
use super::ring_settings::{ENDS_SESSION, RingDesk, add_path_to_ring, edit_ring, offered_adds, offers_of, ring_lines, runs_here};
use crate::app::windows::app_lookup::AppLookup;
use crate::config::{
    BarStyle, IdSource, ModuleSet, RingEdit, RingRefusal, RingSpot, RingTarget, SettingsStore, StoreOperation, TileTarget, ends_session, made_ring_trust,
    ring_edit, ring_record, store_from_text, untrusted_ring_pick,
};
use crate::locale::Catalog;
use crate::platform::InstalledApp;
use crate::ui::copy::Phrase;
use crate::ui::settings_copy as copy;
use crate::ui::{Page, RingKind, RingPageModel, SessionRows, SettingsModel, SettingsView, ring_face, sample_settings};

struct Counting(u64);

impl IdSource for Counting {
    fn next_value(&mut self) -> u64 {
        self.0 += 1;
        self.0
    }
}

fn app(name: &str, program: Option<&str>) -> InstalledApp {
    InstalledApp {
        display_name: name.to_owned(),
        parsing_name: format!("Contoso.{name}"),
        app_user_model_id: None,
        link_target: program.map(str::to_owned),
    }
}

fn target(add: &RingEdit) -> (&RingTarget, &str, Option<&str>) {
    match add {
        RingEdit::Add { target, label, target_path } => (target, label, target_path.as_deref()),
        other => panic!("{other:?}"),
    }
}

#[test]
fn the_offers_run_by_kind_keep_an_app_s_name_and_program_and_never_end_the_session() {
    let store = store_from_text(
        "[command.c]\nname = Build\nkind = open\ntarget = path:C:\\x\n[routine.r]\nname = Morning\n[hive.h]\nname = Writing\n",
    );
    let adds = offered_adds(&store, &[app("Notes", Some(r"C:\Notes\notes.exe")), app("Mail", None)]);
    let mut kinds: Vec<RingKind> = adds.iter().map(|add| RingKind::of(Some(target(add).0))).collect();
    kinds.dedup();
    let order = [RingKind::Command, RingKind::Routine, RingKind::Hive, RingKind::ScreenTool, RingKind::Action, RingKind::App];
    assert_eq!(kinds, order);
    let notes = target(&adds[adds.len() - 2]);
    assert_eq!((notes.1, notes.2), ("Notes", Some(r"C:\Notes\notes.exe")));
    assert_eq!(target(&adds[0]).1, "", "anything else follows its own name");
    for (at, add) in adds.iter().enumerate() {
        assert!(!target(add).0.ends_session());
        assert!(!adds[..at].contains(add), "{add:?} is offered once");
        let mut ids = Counting(0);
        ring_edit(&store, None, add.clone(), &mut ids, &[]).expect("each can be added");
    }
    assert!(ends_session("shut_down"));
}

#[test]
fn the_lines_follow_the_slots_of_both_rings() {
    let store = store_from_text(
        "[ring_item.a]\nslot = 1\nname = More\n[ring_inner.a.x]\nslot = 2\ntarget = builtin:snip\n\
         [ring_item.b]\nslot = 3\ntarget = later:x\n",
    );
    let lines = ring_lines(store.ring(), None, &|pick| ring_face(String::new(), pick.target.as_ref(), None));
    let [Some(more), None, Some(unknown)] = lines.as_slice() else {
        panic!("{lines:?}");
    };
    assert_eq!((more.kind, more.face.name.as_str(), unknown.kind), (RingKind::Second, "More", RingKind::Unknown));
    assert!(matches!(more.inner.as_slice(), [None, Some(tool)] if tool.kind == RingKind::ScreenTool));
}

#[test]
fn the_suggested_set_leaves_out_what_a_policy_turns_off() {
    let store = store_from_text("");
    let lookup = AppLookup::new(&[]);
    let known = |sessions| Known { store: &store, launchers: &[], lookup: &lookup, apps_known: true, probed: &[], sessions, not_added: ModuleSet::NONE };
    assert!(runs_here(&known(SessionRows::default()), "lock"));
    let off = SessionRows { lock: Some(crate::ui::OffReason::TurnedOff), ..SessionRows::default() };
    assert!(!runs_here(&known(off), "lock") && runs_here(&known(off), "terminal"));
}

/// The sections of `store`'s path items that would ask, `trusted` aside.
pub(super) fn asking(store: &SettingsStore, trusted: &[(String, String)]) -> Vec<String> {
    let held = |record: &str, print: &str| trusted.iter().any(|(at, seen)| at == record && seen == print);
    let picks = store.ring().picks().filter_map(|(section, pick)| match &pick.target {
        Some(RingTarget::Tile(tile @ TileTarget::Path(_))) => untrusted_ring_pick(store.ring(), &section, tile, &held),
        _ => None,
    });
    picks.map(|(section, _)| section).collect()
}

#[test]
fn an_item_added_here_never_asks_and_no_other_change_trusts_one_that_did() {
    let mut store = store_from_text(
        "[ring_item.i]\nslot = 1\ntarget = path:C:\\Imported\\x.exe\norigin = import\n[ring_item.m]\nslot = 3\nname = More\n\
         [ring_inner.m.h]\nslot = 1\ntarget = path:C:\\Hand\\y.exe\n",
    );
    let (mut ids, mut trusted) = (Counting(0), Vec::new());
    let asks = ["ring_item.i", "ring_inner.m.h"];
    assert_eq!(asking(&store, &trusted), asks);
    let path = |path: &str| RingEdit::Add {
        target: RingTarget::Tile(TileTarget::Path(path.to_owned())),
        label: String::new(),
        target_path: None,
    };
    let edits = [
        (None, path(r"C:\Imported\x.exe")),
        (Some("m"), path(r"C:\Hand\y.exe")),
        (None, RingEdit::Move { id: "i".to_owned(), slot: 2 }),
        (Some("m"), RingEdit::Move { id: "h".to_owned(), slot: 2 }),
        (None, RingEdit::AddSecond { name: "Tools".to_owned() }),
    ];
    for (parent, edit) in edits {
        let adds = matches!(edit, RingEdit::Add { .. });
        let (operations, id) = ring_edit(&store, parent, edit, &mut ids, &[]).expect("a change");
        store = store.with_operations(&operations).expect("applies").0;
        if adds {
            trusted.extend(made_ring_trust(store.ring(), &ring_record(parent, &id)));
        }
        let mut now = asking(&store, &trusted);
        now.sort();
        assert_eq!(now, ["ring_inner.m.h", "ring_item.i"], "only what did not come from the page");
    }
    assert_eq!(trusted.len(), 2);
    // The same item changed by hand asks again.
    let text = store.line_texts().join("\n").replace(r"C:\Imported\x.exe", r"C:\Changed\z.exe");
    assert_eq!(asking(&store_from_text(&text), &trusted).len(), 3);
}

/// The settings, the page over them, and what was trusted and said.
pub(super) struct Desk {
    pub(super) store: SettingsStore,
    view: SettingsView,
    ids: Counting,
    pub(super) steps: u64,
    pub(super) trusted: Vec<(String, String)>,
    /// What "Run once" trusted.
    pub(super) session: Vec<(String, String)>,
    said: Vec<(Phrase, Option<u64>)>,
}

impl Desk {
    pub(super) fn new(text: &str) -> Desk {
        let mut view = SettingsView::new(sample_settings(), BarStyle::Premium, Catalog::english());
        view.go_to(Page::QuickRing);
        let mut desk =
            Desk { store: store_from_text(text), view, ids: Counting(0), steps: 0, trusted: Vec::new(), session: Vec::new(), said: Vec::new() };
        desk.refresh();
        desk
    }

    fn refresh(&mut self) {
        let lines = ring_lines(self.store.ring(), None, &|pick| ring_face(String::new(), pick.target.as_ref(), None));
        let model = SettingsModel { ring: RingPageModel::new(lines, Vec::new()), ..sample_settings() };
        self.view.set_model(model);
    }

    fn held(&self, parent: Option<&str>) -> usize {
        self.store.ring().ring(parent).map_or(0, <[_]>::len)
    }
}

impl RingDesk for Desk {
    fn store(&self) -> &SettingsStore {
        &self.store
    }
    fn change(&mut self, parent: Option<&str>, edit: RingEdit) -> Result<(Vec<StoreOperation>, String), RingRefusal> {
        ring_edit(&self.store, parent, edit, &mut self.ids, &[])
    }
    fn commit(&mut self, operations: Vec<StoreOperation>) -> Option<u64> {
        self.store = self.store.with_operations(&operations).expect("applies").0;
        self.steps += 1;
        self.refresh();
        Some(self.steps)
    }
    fn trust(&mut self, entries: Vec<(String, String)>) {
        self.trusted.extend(entries);
    }
    fn trust_for_session(&mut self, entries: Vec<(String, String)>) {
        self.session.extend(entries);
    }
    fn trusts(&self, record: &str, print: &str) -> bool {
        self.trusted.iter().any(|(at, seen)| at == record && seen == print)
    }
    fn trusts_for_session(&self, record: &str, print: &str) -> bool {
        self.session.iter().any(|(at, seen)| at == record && seen == print)
    }
    fn work_on_view(&mut self, act: &mut dyn FnMut(&mut SettingsView)) {
        act(&mut self.view);
    }
    fn say(&mut self, words: Phrase, undo: Option<u64>) {
        self.said.push((words, undo));
    }
}

pub(super) const RINGS: &str = "[ring_item.i]\nslot = 1\ntarget = path:C:\\Imported\\x.exe\norigin = import\n[ring_item.m]\nslot = 3\n\
    name = More\n[ring_inner.m.h]\nslot = 1\ntarget = path:C:\\Hand\\y.exe\n";

#[test]
fn only_an_addition_trusts_and_each_change_is_one_step_with_its_undo() {
    let mut desk = Desk::new(RINGS);
    let said = || Some(Phrase::new(copy::STEP_RING_ITEMS));
    edit_ring(&mut desk, None, RingEdit::Move { id: "i".to_owned(), slot: 2 }, None);
    edit_ring(&mut desk, Some("m"), RingEdit::Move { id: "h".to_owned(), slot: 2 }, None);
    edit_ring(&mut desk, None, RingEdit::Remove { id: "i".to_owned() }, said());
    assert_eq!((desk.steps, desk.trusted.len()), (3, 0));
    assert_eq!(desk.said, [(Phrase::new(copy::STEP_RING_ITEMS), Some(3))]);
    let add = |path: &str| RingEdit::Add {
        target: RingTarget::Tile(TileTarget::Path(path.to_owned())),
        label: String::new(),
        target_path: None,
    };
    edit_ring(&mut desk, Some("m"), add(r"C:\New\z.exe"), None);
    assert_eq!((desk.steps, desk.trusted.len()), (4, 1));
    assert!(desk.trusted[0].0.starts_with("ring_inner.m."), "{:?}", desk.trusted);
    assert_eq!(asking(&desk.store, &desk.trusted), ["ring_inner.m.h"], "what came from elsewhere still asks");
}

#[test]
fn a_second_ring_made_here_opens_and_what_is_refused_changes_nothing() {
    let mut desk = Desk::new(RINGS);
    edit_ring(&mut desk, None, RingEdit::AddSecond { name: "Tools".to_owned() }, None);
    let shown = desk.view.ring_shown().expect("the new ring").to_owned();
    assert_eq!(desk.store.ring().ring(Some(&shown)).map(<[_]>::len), Some(0));
    assert!(desk.trusted.is_empty());
    let builtin = |token: &str| RingEdit::Add {
        target: RingTarget::Tile(TileTarget::Builtin(token.to_owned())),
        label: String::new(),
        target_path: None,
    };
    let steps = desk.steps;
    edit_ring(&mut desk, None, builtin("shut_down"), None);
    assert_eq!((desk.steps, desk.said.pop()), (steps, Some((Phrase::new(ENDS_SESSION), None))));
    while desk.held(None) < 8 {
        edit_ring(&mut desk, None, builtin("lock"), None);
    }
    let steps = desk.steps;
    edit_ring(&mut desk, None, builtin("lock"), None);
    assert_eq!((desk.steps, desk.said.pop()), (steps, Some((Phrase::new(copy::RING_FULL), None))));
}

#[test]
fn a_picked_path_goes_to_the_ring_it_was_picked_for_or_nowhere() {
    let path = || r"C:\New\z.exe".to_owned();
    let mut desk = Desk::new(RINGS);
    // The first ring shows by the time the dialog closes.
    add_path_to_ring(&mut desk, Some("m"), RingSpot::Free, path());
    assert_eq!((desk.held(None), desk.held(Some("m")), desk.trusted.len()), (2, 2, 1));
    add_path_to_ring(&mut desk, None, RingSpot::Free, path());
    assert_eq!((desk.held(None), desk.held(Some("m")), desk.trusted.len()), (3, 2, 2));
    edit_ring(&mut desk, None, RingEdit::Remove { id: "m".to_owned() }, None);
    let (steps, trusted) = (desk.steps, desk.trusted.len());
    add_path_to_ring(&mut desk, Some("m"), RingSpot::Free, path());
    assert_eq!((desk.steps, desk.trusted.len(), desk.held(None)), (steps, trusted, 2));
    assert_eq!(desk.said, [(Phrase::new(copy::RING_GONE), None)]);
}

#[test]
fn the_action_names_come_in_the_language_shown() {
    let store = store_from_text("");
    let lookup = AppLookup::new(&[]);
    let known =
        Known { store: &store, launchers: &[], lookup: &lookup, apps_known: true, probed: &[], sessions: SessionRows::default(), not_added: ModuleSet::NONE };
    let french = Catalog::bundled("fr").expect("bundled");
    let mut differ = 0;
    for add in offered_adds(&store, &[]) {
        let RingTarget::Tile(TileTarget::Builtin(token)) = target(&add).0 else {
            panic!("{add:?}");
        };
        let key = crate::ui::copy::builtin_name(token).expect("a name");
        let name = known.name_of(Some(target(&add).0), french);
        assert_eq!(name, french.text(key));
        differ += usize::from(name != Catalog::english().text(key));
    }
    assert!(differ > 10, "{differ}");
}

/// The names of what `apps` adds to the offers while `lookup` tells which
/// apps are there.
pub(in crate::app::state) fn offered_app_names(apps: &[InstalledApp], lookup: &AppLookup) -> Vec<String> {
    let store = store_from_text("");
    let known = Known { store: &store, launchers: &[], lookup, apps_known: true, probed: &[], sessions: SessionRows::default(), not_added: ModuleSet::NONE };
    let offers = offers_of(offered_adds(&store, apps), &|(target, label, path)| {
        let mut face = ring_face(label.unwrap_or_default().to_owned(), Some(target), None);
        if let ItemState::Off(why) = known.state_of(Some(target), path) {
            face.why = Some(Catalog::english().text(why).to_owned());
        }
        face
    });
    offers.into_iter().filter(|offer| offer.kind == RingKind::App).map(|offer| offer.face.name).collect()
}
