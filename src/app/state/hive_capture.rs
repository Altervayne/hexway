//! Making hives from windows that are open, and adding windows to one. A
//! capture records where each window stands now (its visible frame as a
//! share of its screen's work area, or its restored place while minimized)
//! and the rule that finds it again; it moves, restores and activates
//! nothing. A new hive wears the first object colour no hive wears yet, and
//! opens its naming popover. Every change is one step of the bar's history,
//! said on the chip with Undo.

// -- Crate Imports --
use super::AppState;
use super::bar_parts::handle_showing;
use super::hive_screens::HiveScreen;
use super::hive_words::{
    ADDED, ADDED_MANY, CREATED, HISTORY_ADD, HISTORY_NEW, NOT_ADDED, SUGGESTED_NAME, hive_phrase,
    unreadable_reason,
};
use crate::app::windows::identity::{app_user_model_id, program_path};
use crate::app::windows::model::WindowEntry;
use crate::config::{
    BarModule, CaptureContext, CapturedPlace, CapturedWindow, NewHive, PixelBox, SeenScreen, add_all_to_hive,
    capture_rect, create_hive, utc_stamp,
};
use crate::platform::{ScreenRectangle, WindowHandle, WindowSnapshot, snapshot_windows};
use crate::render::theme::OBJECT_COLOURS;
use crate::ui::copy::{Phrase, SENTENCES};

impl AppState {
    /// What a capture writes for `entry` as it stands now, on one of
    /// `screens`.
    pub(super) fn captured_window(
        &self,
        entry: &WindowEntry,
        screens: &[HiveScreen],
        snapshots: &[WindowSnapshot],
    ) -> Option<CapturedWindow> {
        let window = entry.window();
        let snapshot = snapshots
            .iter()
            .find(|snapshot| snapshot.window == window)?;
        let frame = if snapshot.minimized {
            snapshot.placement.as_ref()?.restored()
        } else {
            snapshot.frame?
        };
        let screen = screens
            .iter()
            .position(|screen| Some(&screen.device_name) == snapshot.screen.as_ref())
            .or_else(|| (!screens.is_empty()).then_some(0))?;
        let process_path = program_path(entry);
        Some(CapturedWindow {
            app_user_model_id: app_user_model_id(entry).map(str::to_owned),
            process_name: process_path
                .rsplit(['\\', '/'])
                .next()
                .unwrap_or(process_path)
                .to_owned(),
            explorer_folder: entry
                .identity
                .as_ref()
                .and_then(|identity| identity.explorer_folder.clone()),
            title: entry.reading.title.clone(),
            app: self
                .windows
                .lookup
                .app_of(entry)
                .map(|app| app.parsing_name.clone()),
            place: CapturedPlace {
                screen,
                rect: capture_rect(pixel_box(frame), pixel_box(screens[screen].work_area)),
                maximized: snapshot.maximized,
            },
        })
    }

    /// A capture's context: the store, the screens and when, and the ids it
    /// must not reuse.
    pub(super) fn capture_with<Result>(
        &mut self,
        screens: &[HiveScreen],
        capture: impl FnOnce(CaptureContext<'_>) -> Result,
    ) -> Result {
        let seen: Vec<SeenScreen> = screens.iter().map(HiveScreen::seen).collect();
        let held = self.held_ids();
        let saved = utc_stamp(
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .map_or(0, |since| since.as_secs()),
        );
        capture(CaptureContext {
            store: self.settings.session.store(),
            screens: &seen,
            saved,
            source: &mut self.record_ids,
            held_ids: &held,
        })
    }

    /// The first object colour no hive wears yet.
    pub(super) fn next_hive_color(&self) -> String {
        let hives = self.settings.session.store().hives();
        OBJECT_COLOURS
            .iter()
            .map(|(name, _)| *name)
            .find(|name| {
                !hives.iter().any(|hive| {
                    hive.appearance
                        .color
                        .as_deref()
                        .is_some_and(|color| color.eq_ignore_ascii_case(name))
                })
            })
            .unwrap_or(OBJECT_COLOURS[0].0)
            .to_owned()
    }

    /// Make a hive of the window `bits`, then open the naming popover over
    /// the new hive.
    pub(super) fn new_hive_from_window(&mut self, bar: WindowHandle, bits: isize) {
        let screens = self.hive_screens();
        let Some(entry) = self.windows.model.entry(bits).cloned() else {
            return;
        };
        let Some(window) = self.captured_window(&entry, &screens, &snapshot_windows()) else {
            return;
        };
        let name = self.catalog().text(SUGGESTED_NAME).to_owned();
        self.make_hive(bar, vec![(bits, window)], 0, (name, None));
    }

    /// Make a hive of `windows` (each by its handle bits, as captured), front
    /// first, led by the one at `lead`, named `name` and its line saying
    /// `also` after it, then open the naming popover over it. Each window is
    /// bound to the member it was captured as.
    pub(super) fn make_hive(
        &mut self,
        bar: WindowHandle,
        windows: Vec<(isize, CapturedWindow)>,
        lead: usize,
        (name, also): (String, Option<Phrase>),
    ) {
        let screens = self.hive_screens();
        let count = windows.len();
        let (handles, windows): (Vec<isize>, Vec<CapturedWindow>) = windows.into_iter().unzip();
        let hive = NewHive {
            name: if name.is_empty() {
                self.catalog().text(SUGGESTED_NAME).to_owned()
            } else {
                name
            },
            color: Some(self.next_hive_color()),
            windows,
            lead,
        };
        let (id, operations) = self.capture_with(&screens, |context| create_hive(context, &hive));
        let line = Phrase::counted(CREATED, count).with("hive", hive.name.clone());
        let line = match also {
            Some(also) => Phrase::new(SENTENCES)
                .with_phrase("first", line)
                .with_phrase("next", also),
            None => line,
        };
        if !self.commit_hive_edit(HISTORY_NEW, &operations, line) {
            return;
        }
        if let Some(created) = self.hive_named(&id) {
            self.seed_bindings(&created, &[], &handles);
            // Asked for from a top bar, its button is on the dock below.
            let bar = handle_showing(&self.bars, bar, BarModule::Hives);
            if let Some(index) = self.bars.iter().position(|instance| instance.handle == bar) {
                self.draw_bar_now(index);
            }
            self.open_naming_popover(bar, &created, true);
        }
    }

    /// Add the window `bits` to `hive`, placed where it stands now.
    pub(super) fn add_windows_to_hive(&mut self, hive: &crate::config::HiveRecord, windows: &[isize]) {
        let screens = self.hive_screens();
        let snapshots = snapshot_windows();
        let entries: Vec<WindowEntry> = windows
            .iter()
            .filter_map(|bits| self.windows.model.entry(*bits).cloned())
            .collect();
        let (handles, captured): (Vec<isize>, Vec<CapturedWindow>) = entries
            .iter()
            .filter_map(|entry| Some((entry.bits(), self.captured_window(entry, &screens, &snapshots)?)))
            .unzip();
        let Some(first) = entries.first().filter(|_| !captured.is_empty()) else {
            return;
        };
        match self.capture_with(&screens, |context| add_all_to_hive(context, hive, &captured)) {
            Ok(operations) => {
                let named = hive_phrase(hive.name.as_deref());
                let line = match captured.len() {
                    1 => Phrase::new(ADDED).with("window", first.reading.title.clone()),
                    count => Phrase::counted(ADDED_MANY, count),
                }
                .with_phrase("hive", named);
                let known: Vec<String> = hive.members.iter().map(|member| member.id.clone()).collect();
                if self.commit_hive_edit(HISTORY_ADD, &operations, line) {
                    if let Some(grown) = self.hive_named(&hive.id) {
                        self.seed_bindings(&grown, &known, &handles);
                    }
                }
            }
            Err(unreadable) => {
                let reason = unreadable_reason(&unreadable);
                self.note_hive_line(Phrase::new(NOT_ADDED).with_phrase("reason", reason), None);
            }
        }
    }

    /// Bind each of `windows` to the member of `hive` it was just captured
    /// as: the members not among `known`, in member order. Memory only.
    fn seed_bindings(&mut self, hive: &crate::config::HiveRecord, known: &[String], windows: &[isize]) {
        let mut fresh: Vec<&crate::config::HiveMember> =
            hive.members.iter().filter(|member| !known.contains(&member.id)).collect();
        fresh.sort_by_key(|member| member.order);
        let candidates = super::hive_state::candidates_of(&self.windows.model, &self.windows.net);
        for (member, bits) in fresh.iter().zip(windows) {
            if let Some(candidate) = candidates.iter().find(|candidate| candidate.window.bits() == *bits) {
                self.hives.bindings.rebind(&hive.id, &member.id, candidate);
            }
        }
    }
}

/// A screen rectangle as a capture reads it.
pub(super) fn pixel_box(rectangle: ScreenRectangle) -> PixelBox {
    PixelBox {
        left: rectangle.left,
        top: rectangle.top,
        right: rectangle.right,
        bottom: rectangle.bottom,
    }
}
