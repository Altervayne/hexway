//! Whether Start can be reached, and what a change may do to that. Start is
//! in reach when a bar the pointer can get to shows the Start button; with
//! none, a registered Start hotkey still opens it, but a person may forget a
//! chord, so a change that leaves only the hotkey is kept only when the
//! person keeps it. Every change to the settings is weighed here before it
//! applies: against the file it would leave, with the screens matched again
//! against that file, and while a change waits to be kept, against the file
//! with that change walked back. While Hexway replaces the Windows taskbar,
//! a change that takes the tray, quick settings, the clock or the bell off
//! the last bar the pointer can reach that shows them all is refused: unlike
//! Start, nothing about it needs trying. Pure: the screens, their taskbars,
//! whether a hotkey is held and whether Hexway replaces the taskbar come in.

// -- Crate Imports --
use super::super::live_settings::screen_facts;
use super::directory::{KnownScreen, MainScreen, main_away, rematched};
use super::settings_screens::screen_box;
use crate::config::{
    Applied, BarContext, ConfigFile, DockEdge, EffectiveSettings, NetFacts, ScreenBox,
    SettingsStore,
    Step, StepDirection, StoreOperation, plan_step, resolve_with, start_reach, status_reachable,
};

pub(in crate::app::state) use crate::config::StartReach;
use crate::ui::copy::Phrase;

/// What becomes of a change.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(in crate::app::state) enum Verdict {
    Apply,
    /// Apply it on trial: it stays only when the person keeps it.
    Guard,
    /// It would leave no way to Start at all.
    RefuseNowhere,
    /// A change waits to be kept, and this one would leave Start out of
    /// reach even with that change walked back.
    RefuseUntilKept,
    /// Hexway replaces the Windows taskbar, and the change would leave no bar
    /// the pointer can reach with the tray, quick settings, the clock and the
    /// bell.
    RefuseStatus,
}

/// The change on trial: its step, by the id it keeps through undo and redo,
/// and whether it was applied forward (a commit or a redo) or as an undo.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(in crate::app::state) struct GuardMark {
    pub(in crate::app::state) id: u64,
    pub(in crate::app::state) forward: bool,
}

/// What the weighing knows of the world.
pub(in crate::app::state) struct ReachModel<'a> {
    pub(in crate::app::state) config_file: &'a ConfigFile,
    pub(in crate::app::state) screens: &'a [KnownScreen],
    pub(in crate::app::state) main: Option<&'a MainScreen>,
    /// The edges the Windows taskbar holds, screen by screen.
    pub(in crate::app::state) taskbar_edges: &'a [Vec<DockEdge>],
    /// Whether a Start hotkey is registered now.
    pub(in crate::app::state) hotkey_held: bool,
    /// Hexway replaces the Windows taskbar.
    pub(in crate::app::state) status_net: bool,
}

impl ReachModel<'_> {
    /// What `store` resolves to, its screen records matched again, without
    /// the net: a person's change is weighed on its own, never on the bar
    /// the net would show.
    pub(in crate::app::state) fn effective(&self, store: &SettingsStore) -> EffectiveSettings {
        let screens = rematched(self.screens, store.screens());
        let facts = screen_facts(&screens, self.main, store.bars());
        let context = BarContext {
            main_away: main_away(&screens, store.bars()),
            ..BarContext::default()
        };
        resolve_with(store.look(), self.config_file, &facts, context, crate::config::ThemeRules::UNCHECKED).settings
    }

    /// How Start can be reached with `store` in effect, net aside.
    pub(in crate::app::state) fn reach(&self, store: &SettingsStore) -> StartReach {
        let effective = self.effective(store);
        let boxes: Vec<ScreenBox> = self.screens.iter().map(screen_box).collect();
        let facts = NetFacts {
            screens: &boxes,
            taskbar_edges: self.taskbar_edges,
            hotkey_held: self.hotkey_held,
            status_net: self.status_net,
        };
        start_reach(&effective.screen_bars, effective.start_hotkey, &facts)
    }

    /// Whether a bar the pointer can reach shows every status module with
    /// `store` in effect, net aside.
    pub(in crate::app::state) fn status_shown(&self, store: &SettingsStore) -> bool {
        let effective = self.effective(store);
        let boxes: Vec<ScreenBox> = self.screens.iter().map(screen_box).collect();
        status_reachable(&effective.screen_bars, &boxes, self.taskbar_edges)
    }

    /// What becomes of `operations` made on `store`, applying them first: the
    /// runs that replay steps weigh them here, through the same `verdict_of`
    /// the app weighs every change with.
    #[cfg(test)]
    pub(in crate::app::state) fn verdict(
        &self,
        store: &SettingsStore,
        operations: &[StoreOperation],
        walk_back: Option<&[StoreOperation]>,
    ) -> Verdict {
        match Applied::of(store, operations) {
            Ok(applied) => self.verdict_of(store, &applied, operations, walk_back),
            Err(_) => Verdict::Apply,
        }
    }

    /// What becomes of `operations`, already `applied` to `store`, with
    /// `walk_back` the operations that walk the change on trial back, if one
    /// waits: the one weigh every change goes through.
    pub(in crate::app::state) fn verdict_of(
        &self,
        store: &SettingsStore,
        applied: &Applied,
        operations: &[StoreOperation],
        walk_back: Option<&[StoreOperation]>,
    ) -> Verdict {
        let (before, after) = (self.reach(store), self.reach(applied.store()));
        // No trial may end with no way to Start: keeping it would keep that.
        if after == StartReach::Nowhere && before != StartReach::Nowhere {
            return Verdict::RefuseNowhere;
        }
        if self.status_net && self.status_shown(store) && !self.status_shown(applied.store()) {
            return Verdict::RefuseStatus;
        }
        if let Some(walk_back) = walk_back {
            let settled = store.with_operations(walk_back).and_then(|(settled, _)| {
                let (settled_after, _) = settled.with_operations(operations)?;
                Ok((settled, settled_after))
            });
            return match settled {
                Ok((settled, settled_after))
                    if self.reach(&settled_after) >= self.reach(&settled) =>
                {
                    Verdict::Apply
                }
                _ => Verdict::RefuseUntilKept,
            };
        }
        if after >= before {
            Verdict::Apply
        } else {
            Verdict::Guard
        }
    }
}

/// The operations that walk the change on trial back, against `store`:
/// its `step`, kept with the trial so a new step clearing the history's
/// redo side never loses it, undone when `mark` says it was applied forward
/// and done again when it was an undo.
pub(in crate::app::state) fn walk_back_of(
    step: &Step<Phrase>,
    mark: GuardMark,
    store: &SettingsStore,
) -> Vec<StoreOperation> {
    let direction = if mark.forward {
        StepDirection::Undo
    } else {
        StepDirection::Redo
    };
    plan_step(step, store, direction).operations
}

/// Whether walking the step `id` (back when `undo`) walks the change on
/// trial `mark` back itself, leaving nothing to keep or revert.
pub(in crate::app::state) fn walk_ends_guard(mark: GuardMark, id: u64, undo: bool) -> bool {
    mark.id == id && undo == mark.forward
}
