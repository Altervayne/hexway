//! A module added since the last start registers its shortcut again, ahead
//! of the hives and the routines, so one of those that was given the same
//! chord meanwhile stops working. The first start with the module says so
//! once, on the run chip, with the way to the Keyboard page; `state.ini`
//! keeps which modules it was said for.

// -- Std Imports --
use std::time::{Duration, Instant};

// -- Crate Imports --
use super::super::AppState;
use super::entries::{ShortcutSources, entries, is_added, usage_of};
use crate::app::settings_writer::WriterCommand;
use crate::config::{HotkeyChord, Module, ModuleSet};
use crate::shortcuts::GlobalShortcut;
use crate::ui::copy::{Phrase, TOOK_SHORTCUTS, took_shortcut};
use crate::ui::{HotkeyTarget, LineOffer};

/// How long the line stays: it is said once, and no one waits for it.
const TAKEN_SHOWN_FOR: Duration = Duration::from_secs(20);

/// A chord `module` took from `loser`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct Taken {
    pub(super) module: Module,
    pub(super) chord: HotkeyChord,
    pub(super) loser: HotkeyTarget,
}

/// The module of `came` the shortcut `target` is there with, when it was not
/// there `before` them.
fn came_with(target: &HotkeyTarget, before: ModuleSet, came: ModuleSet) -> Option<Module> {
    let shortcut = match target {
        HotkeyTarget::Measure => GlobalShortcut::Measure,
        HotkeyTarget::Pick => GlobalShortcut::Pick,
        HotkeyTarget::Snap => GlobalShortcut::Capture,
        HotkeyTarget::Clipboard => GlobalShortcut::Clipboard,
        HotkeyTarget::History => GlobalShortcut::History,
        _ => return None,
    };
    let waited = !is_added(shortcut, before);
    let brings = |module: &Module| came.has(*module) && is_added(shortcut, ModuleSet::NONE.with(*module));
    [Module::Hexpick, Module::Hexsnap, Module::Hexspan, Module::Hexboard].into_iter().find(brings).filter(|_| waited)
}

/// The chords the shortcuts that came with the modules not among `before`
/// took: each from the first that asks for the same one after it, which had
/// it until now.
pub(super) fn taken(sources: &ShortcutSources, before: ModuleSet) -> Vec<Taken> {
    let came = sources.modules.without_all(before);
    let asked = entries(sources);
    let holds = |at: usize| asked[..at].iter().all(|earlier| earlier.live != asked[at].live);
    let arrivals = asked.iter().enumerate().filter_map(|(at, entry)| Some((at, entry.live?, came_with(&entry.target, before, came)?)));
    arrivals
        .filter(|(at, ..)| holds(*at))
        .filter_map(|(at, chord, module)| {
            let mut later = asked[at + 1..].iter().filter(|later| later.live == Some(chord));
            let loser = later.find(|later| came_with(&later.target, before, came).is_none())?;
            Some(Taken { module, chord, loser: loser.target.clone() })
        })
        .collect()
}

impl AppState {
    /// Say once which shortcuts the modules added since the last start took,
    /// and keep which are added now. A first start only keeps them.
    pub(in crate::app::state) fn say_shortcuts_taken(&mut self) {
        let before = self.screens.state.modules_seen;
        if self.role.is_module() || before == Some(self.modules) {
            return;
        }
        let taken = before.map(|before| taken(&self.shortcut_sources(), before)).unwrap_or_default();
        let line = match taken.as_slice() {
            [] => None,
            [one] => usage_of(one.loser.clone()).map(|usage| took_shortcut(one.module, one.chord, &self.hotkey_owner(&usage))),
            _ => Some(Phrase::new(TOOK_SHORTCUTS)),
        };
        if let Some(line) = line {
            self.runs.runner.note_line_after(line, Some(LineOffer::Keyboard), TAKEN_SHOWN_FOR, Instant::now());
            self.after_runner_input(Vec::new());
        }
        self.screens.state.modules_seen = Some(self.modules);
        if let (Some(writer), Some(path)) = (&self.workers.settings_writer, &self.screens.state_path) {
            let _ = writer.command_sender().send(WriterCommand::ModulesSeen(path.clone(), self.modules));
        }
    }
}
