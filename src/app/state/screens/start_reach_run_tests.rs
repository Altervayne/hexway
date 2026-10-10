//! Random runs of edits, undos, redos, keeps and reverts on two screens,
//! weighed as the app weighs them: after each, the file holds a Start the
//! pointer can reach, unless the person kept a change that left only the
//! hotkey, and never one with no way to Start.

// -- Crate Imports --
use super::start_reach::{GuardMark, StartReach, Verdict, walk_back_of, walk_ends_guard};
use super::start_reach_tests::{World, applied};
use crate::config::{
    BarEdit, BarProfile, BarVisibility, DockEdge, Edit, History, HotkeySetting, NewScreens,
    SettingsStore, Step, StepDirection, StoreOperation, plan_step, store_from_text,
};
use crate::ui::copy::Phrase;

/// A tiny generator, so a run is the same every time.
struct Random(u64);

impl Random {
    fn below(&mut self, bound: u64) -> u64 {
        self.0 = self
            .0
            .wrapping_mul(6_364_136_223_846_793_005)
            .wrapping_add(1_442_695_040_888_963_407);
        (self.0 >> 33) % bound
    }
}

/// The settings as the app holds them: the file, its history, and the
/// change on trial.
struct Run {
    world: World,
    store: SettingsStore,
    history: History<Phrase>,
    guard: Option<(GuardMark, Step<Phrase>)>,
    kept: bool,
}

impl Run {
    fn walk_back(&self) -> Option<Vec<StoreOperation>> {
        self.guard
            .as_ref()
            .map(|(mark, step)| walk_back_of(step, *mark, &self.store))
    }

    fn commit(&mut self, operations: Vec<StoreOperation>) {
        let walk_back = self.walk_back();
        let verdict = self
            .world
            .model()
            .verdict(&self.store, &operations, walk_back.as_deref());
        if !matches!(verdict, Verdict::Apply | Verdict::Guard) {
            return;
        }
        let Ok((next, changes)) = self.store.with_operations(&operations) else {
            return;
        };
        self.store = next;
        let serial = self.history.record(Step {
            label: Phrase::verbatim("change"),
            changes,
        });
        if verdict == Verdict::Guard {
            let id = serial.and_then(|serial| self.history.id_of(serial));
            self.guard = id.and_then(|id| {
                let (step, _) = self.history.step_with_id(id)?;
                Some((GuardMark { id, forward: true }, step.clone()))
            });
        }
    }

    fn walk(&mut self, undo: bool) {
        let (id, step) = if undo {
            (self.history.newest_undo_id(), self.history.take_undo())
        } else {
            (self.history.newest_redo_id(), self.history.take_redo())
        };
        let (Some(id), Some(step)) = (id, step) else {
            return;
        };
        let direction = if undo {
            StepDirection::Undo
        } else {
            StepDirection::Redo
        };
        let plan = plan_step(&step, &self.store, direction).operations;
        let ends = self
            .guard
            .as_ref()
            .is_some_and(|(mark, _)| walk_ends_guard(*mark, id, undo));
        let verdict = if ends {
            self.guard = None;
            Verdict::Apply
        } else {
            let walk_back = self.walk_back();
            self.world
                .model()
                .verdict(&self.store, &plan, walk_back.as_deref())
        };
        if !matches!(verdict, Verdict::Apply | Verdict::Guard) {
            if undo {
                self.history.redone(step);
            } else {
                self.history.undone(step);
            }
            return;
        }
        self.store = applied(&self.store, &plan);
        if verdict == Verdict::Guard {
            self.guard = Some((GuardMark { id, forward: !undo }, step.clone()));
        }
        if undo {
            self.history.undone(step);
        } else {
            self.history.redone(step);
        }
    }

    fn revert(&mut self) {
        if let Some(walk_back) = self.walk_back() {
            let (mark, _) = self.guard.take().expect("a change waits");
            self.history.take_with_id(mark.id);
            self.store = applied(&self.store, &walk_back);
        }
    }

    /// What the file holds: the settings, with a change on trial walked back.
    fn saved(&self) -> SettingsStore {
        match self.walk_back() {
            Some(walk_back) => applied(&self.store, &walk_back),
            None => applied(&self.store, &[]),
        }
    }

    fn act(&mut self, random: &mut Random) {
        let screen = random.below(2) as usize;
        let edges = [
            DockEdge::Bottom,
            DockEdge::Top,
            DockEdge::Left,
            DockEdge::Right,
        ];
        let profiles = [
            BarProfile::Main,
            BarProfile::Secondary,
            BarProfile::Minimal,
            BarProfile::SameAsMain,
        ];
        match random.below(11) {
            0 => {
                let operations =
                    self.world
                        .edit(&self.store, screen, BarEdit::Enabled(random.below(2) == 0));
                self.commit(operations);
            }
            1 => {
                let edge = edges[random.below(4) as usize];
                let operations = self.world.edit(&self.store, screen, BarEdit::Edge(edge));
                self.commit(operations);
            }
            2 => {
                let visibility = if random.below(2) == 0 {
                    BarVisibility::PopOut
                } else {
                    BarVisibility::Always
                };
                let operations =
                    self.world
                        .edit(&self.store, screen, BarEdit::Visibility(visibility));
                self.commit(operations);
            }
            3 => {
                let profile = profiles[random.below(4) as usize];
                let operations = self
                    .world
                    .edit(&self.store, screen, BarEdit::Profile(profile));
                self.commit(operations);
            }
            4 => {
                let choice = if random.below(2) == 0 {
                    NewScreens::Nothing
                } else {
                    NewScreens::Secondary
                };
                self.commit(vec![Edit::NewScreens(choice).operation()]);
            }
            5 => {
                let hotkey = if random.below(3) == 0 {
                    HotkeySetting::Off
                } else {
                    HotkeySetting::DEFAULT
                };
                self.commit(vec![Edit::StartHotkey(hotkey).operation()]);
            }
            6 | 7 => self.walk(true),
            8 => self.walk(false),
            9 => {
                if self.guard.take().is_some() {
                    self.kept = true;
                }
            }
            _ => self.revert(),
        }
    }
}

#[test]
fn no_run_of_changes_saves_start_out_of_reach_without_a_wait() {
    for seed in 1..=48 {
        let mut random = Random(seed);
        let mut run = Run {
            world: World::new(true),
            store: store_from_text(""),
            history: History::new(),
            guard: None,
            kept: false,
        };
        for turn in 0..60 {
            run.act(&mut random);
            let reach = run.world.model().reach(&run.saved());
            assert_ne!(reach, StartReach::Nowhere, "seed {seed} turn {turn}");
            if !run.kept {
                assert_eq!(reach, StartReach::Button, "seed {seed} turn {turn}");
            }
        }
    }
}
