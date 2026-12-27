//! Running what was picked: the item is read again from the settings as they
//! stand, so one gone or changed since the ring opened runs nothing, and says
//! so. The ring goes first, then the item runs the way that thing runs
//! anywhere else in Hexway, asking in Start when it needs trust. Before
//! anything that takes a picture of the screen the ring is gone from it, with
//! no fade (`screen_use`). All of it happens in the input that picked, which
//! lets a window come to the front.

// -- Crate Imports --
use super::resolve::Known;
use super::screen_use::ScreenTools;
use crate::app::state::AppState;
use crate::app::state::apps_list::module_apps::own_folder;
use crate::app::state::routines::plan::action_named;
use crate::app::state::start_lifecycle::StartSource;
use crate::app::windows::pin_target::program_pin;
use crate::app::windows::slot_launch::running_target;
use crate::config::{HotkeySetting, RingContent, RingItem, RingPick, RingRecords, RingTarget, Runnable, TileTarget, came_from_import, ring_record, runs_elevated};
use crate::locale::TextKey;
use crate::platform::{flush_composition, forget_hotkey_chord, note_held_chord};
use crate::ring::Choice;
use crate::ui::copy::Phrase;
use crate::ui::StartRun;

const CHANGED: TextKey = TextKey::new("ring.changed");

/// What a pick runs, by the path that runs it.
#[derive(Clone, Debug, PartialEq)]
pub(super) enum RingRun {
    /// This routine or quick command.
    Record(TileTarget),
    /// A quick command that types its search in Start.
    Search(TileTarget),
    /// The hive with this id, or the windows put back when it is active.
    Hive(String),
    /// Anything Start runs.
    Start(StartRun),
}

/// What a pick comes to.
#[derive(Clone, Debug, PartialEq)]
pub(super) enum Picked {
    /// The ring closes, and nothing else happens.
    Close,
    /// The ring closes on an empty ring's one item: Settings opens on its
    /// items.
    ChooseItems,
    /// Nothing runs, and the run chip says why about the item named.
    Refused { name: String, why: Phrase },
    Run(RingRun),
}

/// What picking `choice` on a ring showing `shown` comes to, as things stand
/// in `known`. `name_of` gives an item the name it shows.
pub(super) fn picked(known: &Known<'_>, shown: &RingRecords, choice: Choice, name_of: &dyn Fn(&RingPick) -> String) -> Picked {
    if shown.items().is_empty() {
        return Picked::ChooseItems;
    }
    let Some((section, seen)) = item_at(shown, choice) else {
        return Picked::Close;
    };
    let refused = |why: Phrase| Picked::Refused { name: name_of(seen), why };
    let now = known.store.ring().picks().find(|(record, _)| *record == section);
    let Some((_, now)) = now.filter(|(_, now)| still_opens(seen, now, known)) else {
        return refused(Phrase::new(CHANGED));
    };
    if let Some(why) = known.state_of(now.target.as_ref(), now.target_path.as_deref()).reason() {
        return refused(why);
    }
    match &now.target {
        Some(target) => Picked::Run(run_of(known, target, (section, now.target_path.as_deref()), || name_of(seen))),
        None => Picked::Close,
    }
}

/// The item `choice` names on `shown`, by the section it is written as.
fn item_at(shown: &RingRecords, choice: Choice) -> Option<(String, &RingPick)> {
    let at = |items: &[RingItem], slot: usize| items.iter().position(|item| usize::from(item.slot) == slot + 1);
    let first = &shown.items()[at(shown.items(), choice.slot)?];
    let (parent, item) = match (&first.content, choice.inner) {
        (RingContent::Second { items, .. }, Some(inner)) => (Some(first.id.as_str()), &items[at(items, inner)?]),
        _ => (None, first),
    };
    match &item.content {
        RingContent::Pick(pick) => Some((ring_record(parent, &item.id), pick)),
        RingContent::Second { .. } => None,
    }
}

/// Whether `now` opens what `seen` did when the ring opened: the same target,
/// or the app that healing points the same program at.
fn still_opens(seen: &RingPick, now: &RingPick, known: &Known<'_>) -> bool {
    if now.target == seen.target && now.target_path == seen.target_path {
        return true;
    }
    let Some(RingTarget::Tile(TileTarget::Path(program))) = &seen.target else {
        return false;
    };
    program_pin(program, known.lookup).is_some_and(|healed| {
        now.target == Some(RingTarget::Tile(healed.target)) && now.target_path == healed.target_path
    })
}

/// The Hexway action `tile` runs, itself or as its quick command, when that one
/// opens something as administrator. A command marked "Ask first" asks every
/// time on its own path.
fn elevated_action(known: &Known<'_>, tile: &TileTarget) -> Option<TileTarget> {
    let target = match tile {
        TileTarget::Command(id) => {
            let command = known.store.start().commands().iter().find(|command| command.id == *id && !command.ask_first)?;
            match &command.run {
                Runnable::Action(token) => TileTarget::Builtin(token.clone()),
                Runnable::Open { target, .. } => target.clone(),
                Runnable::Run { .. } | Runnable::Search(_) => return None,
            }
        }
        _ => tile.clone(),
    };
    runs_elevated(&target).then_some(target)
}

/// How `target` runs, picked from the item written as `section`.
fn run_of(known: &Known<'_>, target: &RingTarget, (section, target_path): (String, Option<&str>), name: impl Fn() -> String) -> RingRun {
    let tile = match target {
        RingTarget::Hive(id) => return RingRun::Hive(id.clone()),
        RingTarget::Tile(tile) => tile,
    };
    let searches = |id: &str| {
        let command = known.store.start().commands().iter().find(|command| command.id == id);
        command.is_some_and(|command| matches!(command.run, Runnable::Search(_)))
    };
    let action = match tile {
        TileTarget::Builtin(token) => action_named(token),
        _ => None,
    };
    // Someone else chose it: it asks before it first runs as administrator,
    // whether it is the item's own action or its command's.
    let elevated = elevated_action(known, tile).filter(|_| came_from_import(known.store, &section));
    if let Some(target) = elevated {
        return RingRun::Start(StartRun::OpenElevated { target, label: name(), record: Some(section) });
    }
    match (tile, action) {
        (_, Some(action)) => RingRun::Start(StartRun::Quick(action)),
        (TileTarget::Command(id), _) if searches(id) => RingRun::Search(tile.clone()),
        (TileTarget::Command(_) | TileTarget::Routine(_), _) => RingRun::Record(tile.clone()),
        _ => {
            let installed = |name: &str| known.lookup.app_named(name).is_some() || !known.apps_known;
            let target = running_target(tile, target_path, &installed);
            RingRun::Start(StartRun::Open { target, label: name(), record: Some(section) })
        }
    }
}

/// What a pick does to the ring and the desktop, faked in tests.
pub(super) trait RunDesk {
    /// Close the ring, showing the picked item alone as it fades when it
    /// `runs`.
    fn fade(&mut self, runs: bool);
    /// Take the ring off the screen, and wait until the screen shows none.
    fn hide(&mut self);
    fn run(&mut self, run: RingRun);
    fn say(&mut self, name: String, why: Phrase);
    /// Open Settings on the ring's items.
    fn choose_items(&mut self);
}

/// Do what a pick comes to, the ring always first; `screen` says the run is
/// one the ring must be off the screen for.
pub(super) fn run_in_order(desk: &mut impl RunDesk, picked: Picked, screen: bool) {
    match picked {
        Picked::Close => desk.fade(false),
        Picked::ChooseItems => {
            desk.fade(false);
            desk.choose_items();
        }
        Picked::Refused { name, why } => {
            desk.fade(false);
            desk.say(name, why);
        }
        Picked::Run(run) => {
            if screen {
                desk.hide();
            } else {
                desk.fade(true);
            }
            desk.run(run);
        }
    }
}

/// The pick of the open ring's cell `slot`.
struct Pick<'a> {
    app: &'a mut AppState,
    slot: usize,
}

impl RunDesk for Pick<'_> {
    fn fade(&mut self, runs: bool) {
        if let Some(ring) = self.app.ring.open.as_mut().filter(|_| runs) {
            ring.subject.picked = Some(self.slot);
            self.app.draw_ring();
        }
        self.app.close_ring();
    }

    fn hide(&mut self) {
        self.app.close_ring();
        self.app.finish_exits_for_picture();
        // With no compositor to answer, the run goes ahead at once.
        let _ = flush_composition();
    }

    fn run(&mut self, run: RingRun) {
        self.app.run_ring_item(run);
    }

    fn say(&mut self, name: String, why: Phrase) {
        self.app.say_on_chip(Phrase::verbatim(name), why);
    }

    fn choose_items(&mut self) {
        self.app.open_ring_settings();
    }
}

impl AppState {
    /// An item of the open ring was picked: close the ring, then run it. Call
    /// only while handling the input that picked it.
    pub(super) fn pick_ring_item(&mut self, choice: Choice) {
        let Some(ring) = &self.ring.open else {
            return;
        };
        let known = self.known_to_ring(&ring.subject.probed);
        let name_of = |pick: &RingPick| self.ring_pick_face(pick, &known).name;
        let picked = match picked(&known, &ring.subject.records, choice, &name_of) {
            Picked::Run(RingRun::Start(run)) => Picked::Run(RingRun::Start(self.terminal_command(run))),
            picked => picked,
        };
        let tools = ScreenTools {
            records: known.store.start(),
            launchers: known.launchers,
            lookup: known.lookup,
            own_folder: own_folder(),
            not_added: known.not_added,
        };
        let screen = matches!(&picked, Picked::Run(run) if tools.starts_one(run));
        // A second ring's first cell goes back.
        let slot = choice.inner.map_or(choice.slot, |inner| inner + 1);
        run_in_order(&mut Pick { app: self, slot }, picked, screen);
    }

    fn run_ring_item(&mut self, run: RingRun) {
        // Start may open to ask or to search with the shortcut still held.
        if let HotkeySetting::Chord(chord) = self.settings.effective.ring.hotkey {
            note_held_chord(chord);
        }
        match run {
            RingRun::Record(target) => self.run_record(&target.to_text()),
            RingRun::Search(target) => {
                self.open_start(StartSource::Hotkey);
                if self.start.visible {
                    let outcome = self.start.start.run_command(&target);
                    self.act_on_start_outcome(outcome);
                }
            }
            RingRun::Hive(id) => self.toggle_hive(&id),
            RingRun::Start(run) => {
                if let StartRun::Open { target, .. } = &run {
                    self.allow_program_forward(target);
                }
                self.run_or_ask_in_start(run);
            }
        }
        if !self.start.visible {
            forget_hotkey_chord();
        }
    }

    /// Let the app `target` opens come to the front when it already runs with
    /// no window of its own.
    pub(in crate::app::state) fn allow_program_forward(&self, target: &TileTarget) {
        let program = match target {
            TileTarget::App(name) => self.windows.lookup.app_named(name).and_then(|app| app.link_target.clone()),
            TileTarget::Path(path) => Some(path.clone()),
            _ => None,
        };
        if let Some(program) = program {
            self.allow_running_tray_apps(&TileTarget::Path(program), None);
        }
    }
}
