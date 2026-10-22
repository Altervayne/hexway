//! The Screens page's side in the application: each connected screen and
//! each remembered one as the page shows them, and the changes the page asks
//! for, made as steps of the settings history. A screen's first change makes
//! its records; nothing is written for a screen the person never changed.

// -- Crate Imports --
use super::super::AppState;
use super::KnownScreen;
use crate::config::{
    BarEdit, BarProfile, BarTarget, DockEdge, EffectiveBar, IdContext, ScreenBox, SeenScreen,
    StartNet, StoreOperation, bar_edit_operations, forget_screen,
};
use crate::platform::windows_taskbar_edges;
use crate::ui::copy::Phrase;
use crate::ui::settings_copy as copy;
use crate::ui::{RememberedScreen, ScreenLine, StepRow, screen_number};

impl AppState {
    /// The connected screens, as the settings were last resolved against
    /// them, and the screens with a setup that are not connected.
    pub(in crate::app::state) fn screen_lines(&self) -> (Vec<ScreenLine>, Vec<RememberedScreen>) {
        let store = self.settings.session.store();
        let known = &self.settings.screens;
        let lines =
            known
                .iter()
                .zip(&self.settings.effective.screen_bars)
                .enumerate()
                .map(|(index, (screen, bar))| ScreenLine {
                    number: screen_number(&screen.monitor.device_name, index + 1),
                    device_name: screen.monitor.device_name.clone(),
                    name: screen.name.clone(),
                    bounds: screen_box(screen),
                    scale_percent: screen.monitor.dpi * 100 / 96,
                    bar: *bar,
                    written: screen
                        .record
                        .as_ref()
                        .and_then(|record| store.bars().iter().find(|bar| bar.screen == *record))
                        .map(|bar| bar.keys.clone())
                        .unwrap_or_default(),
                    identifiable: screen.is_identifiable(),
                    taskbar_edges: windows_taskbar_edges(screen.monitor.bounds),
                    net_shown: self.settings.net == StartNet::ShowedMain(index),
                    pop_out_refused: self.screens.pop_refusals.iter().any(|(device, _)| {
                        device.eq_ignore_ascii_case(&screen.monitor.device_name)
                    }),
                    pop_out_kept_by_taskbar: self.takeover_holds(),
                    cannot_centre: self.bars.iter().any(|instance| {
                        instance.monitor_device_name.eq_ignore_ascii_case(&screen.monitor.device_name)
                            && instance.bar.cannot_centre()
                    }),
                })
                .collect();
        let connected: Vec<&String> = known
            .iter()
            .filter_map(|screen| screen.record.as_ref())
            .collect();
        let remembered = store
            .bars()
            .iter()
            .filter(|bar| !connected.contains(&&bar.screen))
            .map(|bar| RememberedScreen {
                record: bar.screen.clone(),
                name: store
                    .screens()
                    .iter()
                    .find(|screen| screen.id == bar.screen)
                    .and_then(|screen| screen.name.clone()),
                profile: bar.keys.profile,
                edge: bar.keys.edge,
                written: bar.keys.clone(),
            })
            .collect();
        (lines, remembered)
    }

    /// Change the bar of the screen `device_name` as one step of the
    /// settings history.
    pub(in crate::app::state) fn commit_screen_edit(
        &mut self,
        device_name: &str,
        edit: BarEdit,
        label: Phrase,
        coalesce: Option<StepRow>,
    ) {
        let Some(index) = self.screen_index(device_name) else {
            return;
        };
        let main_before = self.main_screen_number();
        let operations = self.bar_operations(&[index], edit);
        self.commit_checked(label, operations, coalesce, None, Some(device_name));
        let main_after = self.main_screen_number();
        if edit == BarEdit::Profile(BarProfile::Main)
            && let Some(number) = main_before.filter(|before| Some(*before) != main_after)
        {
            let line = Phrase::new(copy::NOW_SECONDARY).with("number", number.to_string());
            self.announce_in_settings(line, None);
        }
    }

    /// Put every connected screen's bar on `edge`, as one step; a bar whose
    /// edge `config.ini` sets stays where it is.
    pub(in crate::app::state) fn put_edge_everywhere(&mut self, edge: DockEdge) {
        let screens: Vec<usize> = (0..self.settings.screens.len())
            .filter(|index| {
                let screen = &self.settings.screens[*index];
                screen.is_identifiable() && !self.edge_locked(&screen.monitor.device_name)
            })
            .collect();
        let operations = self.bar_operations(&screens, BarEdit::Edge(edge));
        let label =
            Phrase::new(copy::STEP_EDGE_EVERYWHERE).with_copy("choice", crate::ui::edge_name(edge));
        self.commit_checked(label, operations, None, None, None);
    }

    /// Forget the setup of the screen record `record`, as one step.
    pub(in crate::app::state) fn forget_remembered_screen(&mut self, record: &str) {
        let store = self.settings.session.store();
        let name = store
            .screens()
            .iter()
            .find(|screen| screen.id == record)
            .and_then(|screen| screen.name.clone());
        let screen = match name {
            Some(name) => Phrase::verbatim(name),
            None => Phrase::new(copy::SOME_SCREEN),
        };
        let (operations, kept) = forget_screen(store, record);
        let label = Phrase::new(copy::STEP_FORGET_SCREEN).with_phrase("screen", screen.clone());
        let serial = self.commit_settings_change(label.clone(), operations, None, None);
        let words = if kept {
            Phrase::new(copy::FORGET_KEPT).with_phrase("screen", screen)
        } else {
            Phrase::new(copy::STEP_DONE).with_phrase("step", label)
        };
        match serial {
            Some(serial) => self.announce_with_undo(words, serial),
            None => self.announce_in_settings(words, None),
        }
    }

    /// The operations that make `edit` on each of the screens at `indices`,
    /// each drawn against the file as the ones before it leave it.
    fn bar_operations(&mut self, indices: &[usize], edit: BarEdit) -> Vec<StoreOperation> {
        let held_ids = self.held_ids();
        let mut store = None;
        let mut operations: Vec<StoreOperation> = Vec::new();
        for index in indices {
            let (Some(screen), Some(bar)) = (
                self.settings.screens.get(*index),
                self.settings.effective.screen_bars.get(*index),
            ) else {
                continue;
            };
            let target = bar_target(screen, bar);
            let current = store.as_ref().unwrap_or(self.settings.session.store());
            let ids = IdContext {
                source: &mut self.record_ids,
                held_ids: &held_ids,
            };
            let mut screen_operations = bar_edit_operations(current, &target, edit, ids);
            if let Ok((next, _)) = current.with_operations(&screen_operations) {
                operations.append(&mut screen_operations);
                store = Some(next);
            }
        }
        operations
    }

    /// The connected screen `device_name`, by its place.
    fn screen_index(&self, device_name: &str) -> Option<usize> {
        self.settings
            .screens
            .iter()
            .position(|screen| screen.monitor.device_name.eq_ignore_ascii_case(device_name))
    }

    /// The main screen's number now.
    fn main_screen_number(&self) -> Option<usize> {
        let index = self
            .settings
            .effective
            .screen_bars
            .iter()
            .position(|bar| bar.is_main)?;
        let device = &self.settings.screens.get(index)?.monitor.device_name;
        Some(screen_number(device, index + 1))
    }
}

/// What an edit needs to know about the screen it is for.
pub(super) fn bar_target(screen: &KnownScreen, bar: &EffectiveBar) -> BarTarget {
    BarTarget {
        screen: SeenScreen {
            record: screen.record.clone(),
            clues: screen.clues.clone(),
            name: screen.name.clone(),
        },
        edge: bar.edge,
        lineup: bar.lineup,
    }
}

pub(super) fn screen_box(screen: &KnownScreen) -> ScreenBox {
    let bounds = screen.monitor.bounds;
    ScreenBox {
        left: bounds.left,
        top: bounds.top,
        right: bounds.right,
        bottom: bounds.bottom,
    }
}
