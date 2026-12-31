//! The Quick ring page over a settings file of its own, for the tests: the
//! ring in the file shown as the application shows it, each change the page
//! asks for made in the file as one step, and walked back.

// -- Std Imports --
use std::time::Instant;

// -- Crate Imports --
use super::{RingAction, RingKind, RingLine, RingOffer, RingPageModel, RingPart};
use crate::config::{
    ConfigFile, Edit, History, IdSource, ModuleSet, ThemeRules, RingContent, RingEdit, RingItem, RingTarget, ScreenFacts, SettingsStore,
    Step, StepDirection, StoreOperation, TileTarget, plan_step, resolve, ring_edit, store_from_text, suggested_set,
};
use crate::locale::Catalog;
use crate::render::theme::Palette;
use crate::render::{LayerPainter, RenderDevice};
use crate::ui::settings::outcome::{SettingsAction, SettingsOutcome};
use crate::ui::settings::pages::Page;
use crate::ui::settings::target::Target;
use crate::ui::settings::test_model::{SCREEN, model};
use crate::ui::settings::{SettingsPainter, SettingsView};
use crate::ui::start::{StartKey, StartKeyEvent, StartModifiers};
use crate::ui::{QuickAction, RingFace, RingIcon, action_logo, ring_face, second_ring_face};

/// A full ring: a second ring of captures, then one of each kind.
pub(in crate::ui) const FULL: &str = "[command.c]\nname = Project folder\nkind = open\ntarget = path:C:\\Projects\n\
    [routine.r]\nname = Morning setup\n[hive.h]\nname = Design\n\
    [ring_item.a]\nslot = 1\nname = Capture\n[ring_inner.a.r]\nslot = 1\ntarget = builtin:snip_region\n\
    [ring_inner.a.v]\nslot = 2\ntarget = builtin:snip_video\n\
    [ring_item.b]\nslot = 2\ntarget = app:Mozilla.Firefox\nlabel = Firefox\n[ring_item.c]\nslot = 3\ntarget = routine.r\n\
    [ring_item.d]\nslot = 4\ntarget = hive.h\n[ring_item.e]\nslot = 5\ntarget = builtin:lock\n\
    [ring_item.f]\nslot = 6\ntarget = builtin:terminal\n[ring_item.g]\nslot = 7\ntarget = builtin:pick_colour\n\
    [ring_item.h]\nslot = 8\ntarget = command.c\n";

struct Counting(u64);

impl IdSource for Counting {
    fn next_value(&mut self) -> u64 {
        self.0 += 1;
        self.0
    }
}

/// What is read to show an item: the settings and the words.
type Read<'a> = (&'a SettingsStore, &'static Catalog);

pub(in crate::ui) fn tile(target: TileTarget) -> RingTarget {
    RingTarget::Tile(target)
}

fn action(token: &str) -> Option<QuickAction> {
    Some(match token {
        "lock" => QuickAction::Lock,
        "snip_region" => QuickAction::SnipRegion,
        "terminal" => QuickAction::Terminal,
        "pick_colour" => QuickAction::PickColour,
        "snip" => QuickAction::Snip,
        "snip_window" => QuickAction::SnipWindow,
        "snip_video" => QuickAction::SnipVideo,
        "measure" => QuickAction::Measure,
        "clipboard_history" => QuickAction::ClipboardHistory,
        _ => return None,
    })
}

fn face((store, catalog): Read<'_>, target: Option<&RingTarget>, label: Option<&str>) -> RingFace {
    let start = store.start();
    let named = match target {
        Some(RingTarget::Hive(id)) => store.hives().iter().find(|hive| hive.id == *id).map(|hive| hive.name_or("").to_owned()),
        Some(RingTarget::Tile(TileTarget::Command(id))) => {
            start.commands().iter().find(|command| command.id == *id).map(|command| command.name.clone())
        }
        Some(RingTarget::Tile(TileTarget::Routine(id))) => {
            start.routines().iter().find(|routine| routine.id == *id).map(|routine| routine.name.clone())
        }
        Some(RingTarget::Tile(TileTarget::Builtin(token))) => {
            crate::ui::copy::builtin_name(token).map(|key| catalog.text(key).to_owned())
        }
        _ => target.map(RingTarget::to_text),
    };
    let token = match target {
        Some(RingTarget::Tile(TileTarget::Builtin(token))) => action(token),
        _ => None,
    };
    let name = label.map(str::to_owned).or(named).unwrap_or_else(|| "Unknown item".to_owned());
    let mut face = ring_face(name, target, token);
    if let Some(logo) = token.and_then(|action| action_logo(action, ModuleSet::NONE)) {
        face.icon = RingIcon::Logo(logo);
    }
    face
}

fn lines(read: Read<'_>, parent: Option<&str>) -> Vec<Option<RingLine>> {
    let ring = read.0.ring();
    let items = ring.ring(parent).unwrap_or_default();
    let line = |item: &RingItem| match &item.content {
        RingContent::Second { name, .. } => RingLine {
            id: item.id.clone(),
            face: second_ring_face(name.clone()),
            kind: RingKind::Second,
            inner: lines(read, Some(&item.id)),
        },
        RingContent::Pick(pick) => RingLine {
            id: item.id.clone(),
            face: face(read, pick.target.as_ref(), pick.label.as_deref()),
            kind: RingKind::of(pick.target.as_ref()),
            inner: Vec::new(),
        },
    };
    (1..=ring.count(parent)).map(|slot| items.iter().find(|item| item.slot == slot).map(line)).collect()
}

fn offers(read: Read<'_>) -> Vec<RingOffer> {
    let (store, _) = read;
    let builtin = |token: &str| tile(TileTarget::Builtin(token.to_owned()));
    let commands = store.start().commands().iter().map(|command| tile(TileTarget::Command(command.id.clone())));
    let routines = store.start().routines().iter().map(|routine| tile(TileTarget::Routine(routine.id.clone())));
    let hives = store.hives().iter().map(|hive| RingTarget::Hive(hive.id.clone()));
    let tools = ["snip_region", "snip_window", "pick_colour", "lock", "terminal", "calculator", "this_pc"].map(builtin);
    let apps = ["Calendar", "Firefox", "Mail", "Notes"].map(|name| tile(TileTarget::App(name.to_owned())));
    let targets = commands.chain(routines).chain(hives).chain(tools).chain(apps);
    targets
        .map(|target| {
            let label = match &target {
                RingTarget::Tile(TileTarget::App(name)) => name.clone(),
                _ => String::new(),
            };
            RingOffer {
                face: face(read, Some(&target), Some(label.as_str()).filter(|label| !label.is_empty())),
                kind: RingKind::of(Some(&target)),
                add: RingEdit::Add { target, label, target_path: None },
            }
        })
        .collect()
}

/// The page's model, its names as `catalog` words them.
pub(in crate::ui) fn ring_model_in(store: &SettingsStore, catalog: &'static Catalog) -> RingPageModel {
    RingPageModel::new(lines((store, catalog), None), offers((store, catalog)))
}

pub(in crate::ui) fn ring_model(store: &SettingsStore) -> RingPageModel {
    ring_model_in(store, Catalog::english())
}

/// The window on the page, and the file behind it.
pub(in crate::ui) struct Desk {
    pub(in crate::ui) view: SettingsView,
    pub(in crate::ui) store: SettingsStore,
    config: ConfigFile,
    history: History<String>,
    ids: Counting,
    device: RenderDevice,
}

impl Desk {
    pub(in crate::ui) fn new(text: &str) -> Desk {
        Desk::with_config(text, ConfigFile::default())
    }

    pub(in crate::ui) fn with_config(text: &str, config: ConfigFile) -> Desk {
        let view = SettingsView::new(model(), crate::config::BarStyle::Premium, Catalog::english());
        let device = RenderDevice::new().expect("a render device");
        let store = store_from_text(text);
        let mut desk = Desk { view, store, config, history: History::new(), ids: Counting(0), device };
        desk.view.go_to(Page::QuickRing);
        desk.refresh();
        desk
    }

    /// Hand the window the file as it stands, and draw it.
    pub(in crate::ui) fn refresh(&mut self) {
        let screens = [ScreenFacts { device_name: SCREEN, is_main: true, is_primary: true, bar: None }];
        let mut fresh = model();
        fresh.settings = resolve(self.store.look(), &self.config, &screens, ThemeRules::UNCHECKED).settings;
        fresh.ring = ring_model(&self.store);
        if !self.view.ring_sheet_open() {
            fresh.ring.offers.clear();
        }
        self.view.set_model(fresh);
        self.draw();
    }

    pub(in crate::ui) fn draw(&mut self) {
        let palette = Palette::CORRIDOR;
        let view = &mut self.view;
        let painted = self.device.draw_pixels(960, 96, |context| SettingsPainter { view, palette: &palette }.paint_base(context));
        painted.expect("drawn");
    }

    pub(in crate::ui) fn press(&mut self, part: RingPart) {
        let target = Target::Ring(part);
        assert!(self.shows(part), "{part:?} answers");
        let outcome = self.view.activate(target, Instant::now());
        self.act(outcome);
    }

    pub(in crate::ui) fn key(&mut self, key: StartKey) {
        self.key_with(key, StartModifiers::default());
    }

    pub(in crate::ui) fn key_with(&mut self, key: StartKey, modifiers: StartModifiers) {
        let outcome = self.view.on_key(StartKeyEvent::Pressed { key, modifiers, repeat: false }, Instant::now());
        self.act(outcome);
    }

    /// Put the focus on slot `at`, as the arrows do.
    pub(in crate::ui) fn focus_slot(&mut self, at: usize) {
        self.view.focus_ring(RingPart::Slot(at));
        self.draw();
    }

    /// Delete on slot `at`.
    pub(in crate::ui) fn delete(&mut self, at: usize) {
        self.focus_slot(at);
        self.key(StartKey::Delete);
    }

    /// Alt with an arrow on slot `at`.
    pub(in crate::ui) fn shift(&mut self, at: usize, key: StartKey) {
        self.focus_slot(at);
        self.key_with(key, StartModifiers { alt: true, ..StartModifiers::default() });
    }

    /// Type `text`, each character's key pressed anew.
    pub(in crate::ui) fn type_text(&mut self, text: &str) {
        for character in text.chars() {
            self.view.typed_fresh();
            let outcome = self.view.on_key(StartKeyEvent::Character(character), Instant::now());
            self.act(outcome);
        }
    }

    /// Hear Space again, its key still down.
    pub(in crate::ui) fn hold_space(&mut self) {
        let outcome = self.view.on_key(StartKeyEvent::Character(' '), Instant::now());
        self.act(outcome);
    }

    /// Whether `part` was drawn where it answers.
    pub(in crate::ui) fn shows(&self, part: RingPart) -> bool {
        self.view.hits.iter().any(|(_, target)| *target == Target::Ring(part))
    }

    pub(in crate::ui) fn act(&mut self, outcome: SettingsOutcome) {
        match outcome.action {
            SettingsAction::Ring(RingAction::Edit { parent, edit, .. }) => {
                let second = matches!(edit, RingEdit::AddSecond { .. });
                let (operations, id) =
                    ring_edit(&self.store, parent.as_deref(), edit, &mut self.ids, &[]).expect("a change the page offers");
                self.commit(&operations);
                if second {
                    self.view.show_second_ring(&id);
                }
            }
            SettingsAction::Ring(RingAction::Suggest) => {
                let operations = suggested_set(&self.store, "Capture", &|_| true, &mut self.ids, &[]).expect("a set");
                self.commit(&operations);
            }
            SettingsAction::Ring(RingAction::Offer) => self.view.set_ring_offers(ring_model(&self.store).offers),
            SettingsAction::Commit { edits, .. } => {
                let operations: Vec<StoreOperation> = edits.iter().flat_map(Edit::operations).collect();
                self.commit(&operations);
            }
            SettingsAction::Undo => {
                let step = self.history.take_undo().expect("a step");
                let plan = plan_step(&step, &self.store, StepDirection::Undo);
                assert_eq!(plan.skipped, 0);
                self.store = self.store.with_operations(&plan.operations).expect("applies").0;
            }
            SettingsAction::None => {}
            other => panic!("{other:?}"),
        }
        self.refresh();
    }

    fn commit(&mut self, operations: &[StoreOperation]) {
        let (after, changes) = self.store.with_operations(operations).expect("applies");
        self.store = after;
        self.history.record(Step { label: String::new(), changes });
    }

    /// The names on the card's lines, an empty slot as a dash.
    pub(in crate::ui) fn names(&self) -> Vec<String> {
        let shown = self.view.model.ring.shown().iter();
        shown.map(|line| line.as_ref().map_or("-".to_owned(), |line| line.face.name.clone())).collect()
    }

    pub(in crate::ui) fn file(&self) -> Vec<String> {
        self.store.line_texts().iter().map(|line| line.to_string()).collect()
    }
}
