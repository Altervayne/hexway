//! Hexpick's own files as the settings window edits them: its `settings.ini`
//! (the Screen tools page, the favourites) with the live store, a writer and
//! a history of steps of its own, and its pick history, which the colour
//! history window lists and clears. Hexway's own `settings.ini` and its
//! history are never touched from here, and no key of Hexpick's enters them:
//! one step touches one file, and Undo takes the newest step of either.

// Submodules.
mod book;
mod commits;
mod holders;
mod order;
mod outcomes;
mod walk;

pub(in crate::app::state) use holders::file_of;
pub(in crate::app::state) use order::{SettingsFile, UndoOrder};

// -- Std Imports --
use std::sync::Arc;

// -- Crate Imports --
use super::settings_window::LastStep;
use crate::app::hexpick_writer::HexpickWriter;
use crate::app::request_worker::{OutcomeQueue, outcome_queue};
use crate::config::{
    HexColour, HexpickSave, HexpickSession, HexpickSettings, History, Palette, PickHistory, SettingsPaths,
    hexpick_history_path, hexpick_settings_paths, load_hexpick_settings, load_history,
};
use crate::ui::copy::Phrase;

/// What the settings app keeps for Hexpick's files.
pub(in crate::app::state) struct HexpickSide {
    /// The live store, read at startup and held for the run.
    session: Option<HexpickSession>,
    paths: Option<SettingsPaths>,
    /// Steps of Hexpick's file, apart from `settings.ini`'s, and the order
    /// every step of either was made in.
    pub(in crate::app::state) history: History<Phrase>,
    pub(in crate::app::state) last_step: Option<LastStep>,
    pub(in crate::app::state) order: UndoOrder,
    /// What the writer's saves did, apart from Hexway's own.
    outcomes: OutcomeQueue<HexpickSave>,
    writer: Option<HexpickWriter>,
    /// The pick history as the colour history window lists it, read from its
    /// file once and kept in step with every pick and clear after.
    pub(in crate::app::state) colours: PickHistory,
    colours_read: bool,
}

impl Default for HexpickSide {
    fn default() -> HexpickSide {
        HexpickSide {
            session: None,
            paths: None,
            history: History::new(),
            last_step: None,
            order: UndoOrder::default(),
            outcomes: outcome_queue(),
            writer: None,
            colours: PickHistory::default(),
            colours_read: false,
        }
    }
}

impl HexpickSide {
    /// Read Hexpick's `settings.ini` once, writing nothing.
    pub(in crate::app::state) fn load(&mut self) {
        let paths = hexpick_settings_paths();
        let (store, baseline) = load_hexpick_settings(paths.as_ref());
        self.session = Some(HexpickSession::new(store, baseline));
        self.paths = paths;
    }

    /// Every setting of the file, the defaults before it is read.
    pub(in crate::app::state) fn settings(&self) -> HexpickSettings {
        self.session.as_ref().map(|session| *session.settings()).unwrap_or_default()
    }

    /// The favourites' palettes, in order.
    pub(in crate::app::state) fn palettes(&self) -> &[Palette] {
        self.session.as_ref().map(HexpickSession::palettes).unwrap_or_default()
    }

    /// The colours starred, in order.
    pub(in crate::app::state) fn favourites(&self) -> Vec<HexColour> {
        let palettes = self.palettes();
        palettes.first().map(|palette| palette.swatches.iter().map(|swatch| swatch.colour).collect()).unwrap_or_default()
    }

    /// Read the pick history from its file, once.
    pub(in crate::app::state) fn read_colours(&mut self) {
        if !std::mem::replace(&mut self.colours_read, true) {
            let size = self.settings().picker.history_size;
            self.colours = load_history(hexpick_history_path().as_deref(), size);
        }
    }

    /// The queue the writer reports its saves to.
    fn outcome_queue(&self) -> OutcomeQueue<HexpickSave> {
        Arc::clone(&self.outcomes)
    }
}
