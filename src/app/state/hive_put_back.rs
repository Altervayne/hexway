//! Putting windows back, and the chip's Undo. Put back takes the newest
//! record a switch made, or, from a line's Undo, exactly the record of the
//! switch that line names. The window in front then comes forward in the
//! handler of the click or key that asked, unless a window opened since
//! would fall behind it; then the arranger returns every recorded window not
//! as it was to its state and visible frame, back to front, and stacks them
//! behind it in the recorded order. A window put back maximized while not
//! in front fills its screen, and maximizes when it next comes forward. It
//! is silent unless something was skipped. The chip's Undo puts back after
//! a switch, or walks the bar's history back after a hive edit.

// -- Crate Imports --
use super::AppState;
use super::hive_state::{LineUndo, SwitchUnderWay};
use super::hive_words::{NOTHING_TO_PUT_BACK, PUT_BACK_NAME, skip_note};
use crate::app::arranger_jobs::ArrangeJob;
use crate::app::hives::hive_steps::HiveStep;
use crate::app::hives::put_back::{PutBackRecord, Return, replay_plan};
use crate::platform::{ForeignWindow, PlaceFrame, PlaceState, PlaceTarget, snapshot_windows};
use crate::ui::copy::Phrase;

impl AppState {
    /// Put back the desktop as the newest switch found it. Call only while
    /// handling the input that gives Hexway the foreground.
    pub(super) fn put_windows_back(&mut self) {
        let record = self.hives.put_back.pop();
        self.put_record_back(record);
    }

    /// Put `record` back. Call only while handling the input that gives
    /// Hexway the foreground.
    fn put_record_back(&mut self, record: Option<PutBackRecord>) {
        self.on_windows_changed();
        let Some(record) = record else {
            self.note_hive_line(Phrase::new(NOTHING_TO_PUT_BACK), None);
            return;
        };
        self.reconcile_windows();
        let connected: Vec<String> = self
            .hive_screens()
            .into_iter()
            .map(|screen| screen.device_name)
            .collect();
        let plan = replay_plan(&record, &snapshot_windows(), &connected);
        let number = self.next_switch();
        self.hives.active = None;
        if let Some(front) = plan.front {
            self.activate_window(front.bits(), None);
        }
        let mut switch = SwitchUnderWay {
            hive: None,
            name: Phrase::new(PUT_BACK_NAME),
            number,
            windows: record
                .windows
                .iter()
                .map(|recorded| recorded.window)
                .collect(),
            ..SwitchUnderWay::default()
        };
        for (window, skip) in &plan.skipped {
            switch
                .notes
                .push(skip_note(self.window_title(*window), *skip));
        }
        let mut steps: Vec<(ForeignWindow, HiveStep)> = Vec::new();
        for (window, back) in &plan.returns {
            if let Return::Maximize {
                placement: Some(placement),
                ..
            } = back
            {
                self.hives
                    .maximize_later
                    .retain(|(later, _)| later.is_alive() && later != window);
                self.hives.maximize_later.push((*window, *placement));
            }
            steps.push((*window, step_of(back)));
        }
        let mut after = plan.chain_after;
        for window in &plan.chain {
            steps.push((*window, HiveStep::StackBehind(after)));
            after = Some(*window);
        }
        self.send_hive_steps(steps, &mut switch);
        self.hives.switch = Some(switch);
        self.finish_switch_if_done();
        self.refresh_window_lists();
    }

    /// A window put back maximized while not in front came forward: it
    /// maximizes now, while it still fills its screen.
    pub(super) fn maximize_if_put_back(&mut self, bits: isize) {
        let Some(at) = self
            .hives
            .maximize_later
            .iter()
            .position(|(window, _)| window.bits() == bits)
        else {
            return;
        };
        let (window, placement) = self.hives.maximize_later.remove(at);
        if self.windows.model.entry_of(window).is_some() && window.is_alive() {
            self.send_arrangement(window, ArrangeJob::Maximize(placement));
        }
    }

    /// The chip's Undo: undo exactly what its line said was done.
    pub(super) fn undo_from_line(&mut self) {
        match self.hives.line_undo.take() {
            Some(LineUndo::PutBack(number)) => {
                let record = self.hives.put_back.take(number);
                self.put_record_back(record);
            }
            Some(LineUndo::BarEdit(serial)) => self.walk_bar_history(serial),
            Some(LineUndo::SettingsEdit(serial)) => self.undo_settings_step(serial),
            None => {}
        }
    }
}

/// The arranger step that returns a window.
fn step_of(back: &Return) -> HiveStep {
    match back {
        Return::Minimize => HiveStep::Minimize,
        Return::Restore => HiveStep::Restore,
        Return::Frame { screen, frame } => HiveStep::Place(PlaceTarget {
            screen: screen.clone(),
            frame: PlaceFrame::Visible(*frame),
            state: PlaceState::Normal,
        }),
        Return::Maximize { screen, placement } => HiveStep::Maximize {
            screen: screen.clone(),
            placement: *placement,
        },
    }
}
