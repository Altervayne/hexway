//! Screens: each connected screen as Hexway knows it (its identity and the
//! screen record it matches), and what the application keeps for the screens
//! a person sets up.

// Submodules.
mod directory;
mod funnel;
mod guard;
mod guard_chip;
mod identify;
mod move_bar;
mod move_bar_chip;
mod move_bar_ghost;
mod move_commit;
mod move_steps;
mod new_screen_notice;
mod notice_window;
mod settings_screens;
mod start_reach;
mod surface_rebind;
#[cfg(test)]
mod start_reach_run_tests;
#[cfg(test)]
mod start_reach_status_tests;
#[cfg(test)]
mod dock_form_tests;
#[cfg(test)]
mod start_reach_tests;
#[cfg(test)]
mod start_reach_trial_tests;

// -- Std Imports --
use std::cell::RefCell;
use std::path::PathBuf;

// -- Crate Imports --
use super::chip_dock_place::ChipRank;
use crate::config::{StateFile, default_state_path, load_state};
use crate::platform::{PopOutRefusal, ScreenIdentity, WindowHandle};

pub(super) use directory::{KnownScreen, MainScreen, main_away, screen_places};
pub(super) use start_reach::{GuardMark, Verdict, walk_ends_guard};
pub(super) use notice_window::NoticeWindow;

/// What the application keeps for screens.
#[derive(Default)]
pub(super) struct ScreenState {
    /// Each connected screen's identity by device name, read once until the
    /// displays change.
    pub(super) identities: RefCell<Vec<(String, ScreenIdentity)>>,
    /// The numbers Identify shows.
    identify: identify::Identify,
    /// The notices the person dismissed, and where that is written.
    pub(super) state: StateFile,
    pub(super) state_path: Option<PathBuf>,
    /// Setup's answer on looking for updates, until it is done with.
    pub(super) updates_answer: Option<super::setup::SetupAnswer>,
    /// The new screen notice: whether it was offered this run, and its chip
    /// while it shows.
    new_screen_offered: bool,
    new_screen_notice: Option<notice_window::NoticeWindow>,
    /// Each screen whose bar was asked to pop out and stays visible, by
    /// device name, and why.
    pub(super) pop_refusals: Vec<(String, PopOutRefusal)>,
    /// The change waiting to be kept or reverted, and whether one is being
    /// committed now.
    guard: Option<guard::Guard>,
    pub(super) guard_pending: bool,
    /// Whether the person kept a change that left only the hotkey reaching
    /// Start, so it is not said again.
    pub(super) reach_accepted: bool,
    /// The line a bar says the first time it pops out on a screen.
    pub(super) pop_out_line: Option<NoticeWindow>,
    /// The bar waiting to be dragged to another edge, or being dragged.
    moving: Option<move_bar::MoveBar>,
}

impl ScreenState {
    /// The notice this state holds that stands at `rank`, while one shows.
    pub(in crate::app::state) fn notice_of(&mut self, rank: ChipRank) -> Option<&mut NoticeWindow> {
        match rank {
            ChipRank::Keep => self.guard.as_mut().and_then(|guard| guard.chip.as_mut()),
            ChipRank::NewScreen => self.new_screen_notice.as_mut(),
            ChipRank::PopOut => self.pop_out_line.as_mut(),
            _ => None,
        }
    }

    /// Whether a change waits to be kept or reverted.
    pub(in crate::app::state) fn waits_for_keep(&self) -> bool {
        self.guard.is_some()
    }

    /// Whether something the screens show on a bar keeps it out: a change
    /// waiting to be kept or reverted on its screen `device`, or the bar
    /// being moved.
    pub(super) fn holds_bar(&self, bar: WindowHandle, device: &str) -> bool {
        self.guard_on(device) || self.moving.as_ref().is_some_and(|moving| moving.bar == bar)
    }

    /// Whether a change waiting to be kept shows its chip by the bar of the
    /// screen `device`.
    pub(super) fn guard_on(&self, device: &str) -> bool {
        self.guard.as_ref().is_some_and(|guard| {
            guard
                .device
                .as_ref()
                .is_some_and(|held| held.eq_ignore_ascii_case(device))
        })
    }

    /// The change on trial, if one waits.
    pub(super) fn guard_mark(&self) -> Option<start_reach::GuardMark> {
        self.guard.as_ref().map(|guard| guard.mark)
    }

    /// The state for a run: the notices dismissed so far are read, never
    /// written.
    pub(super) fn new() -> ScreenState {
        let state_path = default_state_path();
        ScreenState {
            state: load_state(state_path.as_deref()),
            state_path,
            ..ScreenState::default()
        }
    }
}
