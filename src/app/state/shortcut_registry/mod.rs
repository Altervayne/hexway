//! The shortcut registry's live side: the global table resolved against the
//! settings, the screen tools and the store into one entry per shortcut, in
//! the order that settles a clash (`entries`); who holds a chord, for
//! registration or for a chord being recorded (`holder`); where each stands,
//! refusals included (`status`); the hotkeys' sync over a host the state
//! lends it (`sync`); and Print Screen's switch, its rule and its sync
//! (`switch`); and what a module that came back took from a hive or a
//! routine, said once (`taken`). Registration numbers and dispatch stay with the hotkeys' own
//! files.

// Submodules.
mod entries;
#[cfg(test)]
mod equivalence_tests;
#[cfg(test)]
mod hive_hotkeys_tests;
mod holder;
#[cfg(test)]
mod modules_tests;
#[cfg(test)]
mod oracle;
#[cfg(test)]
mod rows_tests;
mod shortcut_rows;
#[cfg(test)]
mod shortcut_rows_tests;
#[cfg(test)]
mod sources_tests;
mod status;
mod switch;
mod sync;
mod taken;
#[cfg(test)]
mod sync_tests;

// -- Crate Imports --
use super::AppState;
use crate::config::BarPart;

// Re-exported for the hotkeys' sync, dispatch and clash checks.
pub(super) use entries::{LiveFacts, ShortcutSources, target_of};
pub(super) use holder::{Gate, holder_of, registrable};
pub(super) use status::{Refusal, RefusalBook};
pub(super) use switch::{SwitchHost, print_screen_entry, sync_switch};
pub(super) use sync::{HeldHotkey, NumberedHost, RefusalHost, StartHost, sync_numbered, sync_start};

/// The state lent to the hotkeys' sync as its host.
pub(super) struct LiveHotkeys<'state>(pub(super) &'state mut AppState);

impl AppState {
    /// What the registry reads, as the state holds it now.
    pub(super) fn shortcut_sources(&self) -> ShortcutSources<'_> {
        let live = LiveFacts {
            // Hexway registers every added module's chord, so a module's own
            // program checks a chord against them all.
            modules: self.modules.and(self.snap_editors.installed()),
            tray_held: self.tray.role.holds(),
            docked: self.settings.effective.bars.iter().any(|bar| bar.part == BarPart::Dock),
            measure: self.screen_tool.hotkey(),
            pick: self.screen_tool.pick_hotkey(),
            snap: self.screen_tool.snap_hotkey(),
            print_screen: self.hives.print_screen.switch(),
            print_screen_owner: self.hives.print_screen.owner(),
            clipboard: self.settings_app.hexboard.board_settings().hotkey,
        };
        ShortcutSources::gather(&self.settings.effective, self.settings.session.store(), live, &self.hexpick_settings())
    }
}

impl RefusalHost for LiveHotkeys<'_> {
    fn refusals(&mut self) -> &mut RefusalBook {
        &mut self.0.hives.refusals
    }
}
