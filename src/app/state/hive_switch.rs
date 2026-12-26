//! Bringing a hive forward. A click reads every window afresh, binds the
//! hive's members, records the desktop for put back, and plans the switch;
//! then, in that click's own handler, the lead comes to the front while the
//! click's right to the foreground is fresh. Every other step goes to the
//! arranger under the switch's number: members come back from minimized, go
//! to their places, stack behind the lead, and in "Only this hive" the rest
//! of the hive's screens minimizes last. A window the person brings forward
//! meanwhile, or a display change, moves the number on, and the steps still
//! out do nothing. A second click within the double-click time is ignored;
//! a click on the active hive puts the windows back.

// -- Std Imports --
use std::time::Instant;

// -- Crate Imports --
use super::AppState;
use super::hive_state::{SwitchUnderWay, candidates_of, expanded_path};
use super::hive_words::{ALL_CLOSED, AWAY, NO_WINDOWS_YET, hive_phrase, skip_note};
use crate::app::arranger_jobs::ArrangeJob;
use crate::app::hives::hive_steps::HiveStep;
use crate::app::hives::put_back::PutBackRecord;
use crate::app::hives::switch_members::{
    ConnectedRecord, behind_window_in_use, place_target, switch_members,
};
use crate::app::hives::switch_plan::{MemberTarget, SeenWindow, SwitchPlan, plan_switch};
use crate::config::{HiveMode, HiveRecord};
use crate::platform::{
    Foreground, ForeignWindow, WindowHandle, double_click_time, foreground, snapshot_windows,
};
use crate::ui::copy::Phrase;

impl AppState {
    /// A click on a hive's button finished; `shift` brings it forward in
    /// its other mode, once.
    pub(super) fn on_hive_click(&mut self, bar: WindowHandle, key: u64, shift: bool) {
        let Some(hive) = self.hive_of_key(key) else {
            return;
        };
        let now = Instant::now();
        if self.hives.guard.holds(key, now, double_click_time()) {
            return;
        }
        self.hives.guard.arm(key, now);
        self.note_front_asked();
        self.close_flyout(false);
        if self.hives.active.as_deref() == Some(hive.id.as_str()) && !shift {
            self.put_windows_back();
            return;
        }
        let mode = hive.mode_or(self.settings.effective.hives.default_mode);
        let mode = if shift { mode.other() } else { mode };
        self.bring_hive_forward_from(Some(bar), &hive, mode);
    }

    /// Bring `hive` forward in `mode` as the person asked, from `bar` when it
    /// was asked there: a click, a hotkey, the menu or the card. When it
    /// reopens closed members its rebuild runs first. Call only while
    /// handling the input that gives Hexway the foreground.
    pub(super) fn bring_hive_forward_from(
        &mut self,
        bar: Option<WindowHandle>,
        hive: &HiveRecord,
        mode: HiveMode,
    ) {
        if !self.begin_rebuild(bar, hive, mode) {
            self.bring_hive_forward(&hive.id, mode);
        }
    }

    /// A routine step brings the hive `id` forward in its own mode, never
    /// running its rebuild.
    pub(super) fn bring_routine_hive(&mut self, id: &str) {
        if let Some(hive) = self.hive_named(id) {
            let mode = hive.mode_or(self.settings.effective.hives.default_mode);
            self.bring_hive_forward(id, mode);
        }
    }

    /// Bring the hive `id` forward in `mode`. Call only while handling the
    /// input that gives Hexway the foreground.
    pub(super) fn bring_hive_forward(&mut self, id: &str, mode: HiveMode) {
        self.bring_hive_forward_as(id, mode, false);
    }

    /// Bring the hive `id` forward in `mode`; `quiet` lands it behind the
    /// window in use, activating and minimizing nothing.
    pub(super) fn bring_hive_forward_as(&mut self, id: &str, mode: HiveMode, quiet: bool) {
        // Changes already heard (Start hiding on the press, say) are taken
        // now, so none of them reads as the person choosing a window later.
        self.on_windows_changed();
        self.reconcile_windows();
        let Some(hive) = self.hive_named(id) else {
            return;
        };
        let snapshot = snapshot_windows();
        let screens: Vec<ConnectedRecord> = self
            .hive_screens()
            .into_iter()
            .map(|screen| (screen.record, screen.device_name))
            .collect();
        let (members, away, titles) = {
            let candidates = candidates_of(&self.windows.model, &self.windows.net);
            let spots = self.hive_spots(&hive, &candidates);
            let guessed = self.hives.bindings.guessed(&hive, &candidates, &expanded_path, &spots);
            self.hives.guessed.retain(|(id, _)| *id != hive.id);
            self.hives.guessed.extend(guessed.into_iter().map(|member| (hive.id.clone(), member)));
            let bound = self.hives.bindings.bind(&hive, &candidates, &expanded_path, &spots);
            let (members, away) = switch_members(&hive, &bound, &candidates, &screens);
            let titles: Vec<(String, String)> = bound
                .iter()
                .filter_map(|(member, at)| {
                    at.map(|at| (member.clone(), candidates[at].facts.title.to_owned()))
                })
                .collect();
            (members, away, titles)
        };
        let seen: Vec<SeenWindow> = snapshot.iter().map(SeenWindow::of).collect();
        let mut plan = plan_switch(&seen, &members, mode);
        if quiet {
            plan = behind_window_in_use(
                plan,
                self.windows.model.active().map(|entry| entry.window()),
            );
        }
        if plan.members.is_empty() {
            let line = match hive
                .members
                .iter()
                .filter(|member| member.is_usable())
                .count()
            {
                0 => Phrase::new(NO_WINDOWS_YET)
                    .with_phrase("hive", hive_phrase(hive.name.as_deref())),
                count => Phrase::counted(ALL_CLOSED, count)
                    .with_phrase("hive", hive_phrase(hive.name.as_deref())),
            };
            self.note_hive_line(line, None);
            return;
        }
        let number = self.next_switch();
        let front = self.window_in_front();
        let changed = plan.changed();
        self.hives
            .put_back
            .push(PutBackRecord::of(number, &snapshot, front, &changed));
        // The lead first, while this input's right to the foreground holds.
        if let Some(lead) = plan.lead {
            self.activate_window(lead.bits(), None);
        } else if let Some(lead) = plan.members.first().filter(|_| quiet) {
            self.windows.model.flashed(lead.window.bits());
        }
        let mut switch = SwitchUnderWay {
            hive: Some(hive.id.clone()),
            name: hive_phrase(hive.name.as_deref()),
            number,
            windows: plan.members.iter().map(|member| member.window).collect(),
            ..SwitchUnderWay::default()
        };
        for (member, skip) in &plan.skipped {
            let label = || hive.members.iter().find(|known| known.id == *member).map(|known| self.member_label_of(&hive, known));
            let title = titles.iter().find(|(id, _)| id == member).map(|(_, title)| title.clone()).or_else(label);
            switch.notes.push(skip_note(Phrase::verbatim(title.unwrap_or_default()), *skip));
        }
        if away > 0 {
            switch.notes.push(Phrase::counted(AWAY, away));
        }
        let open: Vec<String> = titles.iter().map(|(member, _)| member.clone()).collect();
        switch.notes.extend(self.no_step_notes(&hive, &open));
        let targets: Vec<MemberTarget> = plan
            .members
            .iter()
            .filter_map(|member| member.target.clone())
            .collect();
        self.show_outlines(&targets);
        self.send_switch(&plan, &mut switch);
        if !quiet {
            self.hives.active = Some(hive.id.clone());
        }
        self.hives.switch = Some(switch);
        self.finish_switch_if_done();
        self.refresh_window_lists();
    }

    /// The window really in front, read now: the model's last word may lag
    /// a shell surface that took the foreground and gave it back. With the
    /// desktop or such a surface in front there is no front window; with one
    /// of Hexway's own (Start, a menu), the window under it is.
    pub(super) fn window_in_front(&self) -> Option<ForeignWindow> {
        match foreground() {
            Foreground::Window(bits) => self.windows.model.entry(bits).map(|entry| entry.window()),
            Foreground::Hexway => self.windows.model.active().map(|entry| entry.window()),
            Foreground::Nothing => None,
        }
    }

    /// Send a switch's steps to the arranger, in order.
    fn send_switch(&mut self, plan: &SwitchPlan, switch: &mut SwitchUnderWay) {
        let mut steps: Vec<(ForeignWindow, HiveStep)> = Vec::new();
        for member in &plan.members {
            let restore = member.restore && Some(member.window) != plan.lead;
            if restore {
                steps.push((member.window, HiveStep::Restore));
            }
            if let Some(target) = &member.target {
                steps.push((member.window, HiveStep::Place(place_target(target))));
            } else if !restore {
                // It stays where it is: it has landed already.
                switch.landed.push(member.window);
            }
        }
        let mut after = plan.chain_after;
        for window in &plan.chain {
            steps.push((*window, HiveStep::StackBehind(after)));
            after = Some(*window);
        }
        for window in &plan.minimize {
            steps.push((*window, HiveStep::Minimize));
        }
        self.send_hive_steps(steps, switch);
    }

    /// Send `steps` under `switch`'s number, each only to a window still the
    /// one the model knows.
    pub(super) fn send_hive_steps(
        &mut self,
        steps: Vec<(ForeignWindow, HiveStep)>,
        switch: &mut SwitchUnderWay,
    ) {
        for (window, step) in steps {
            if self.windows.model.entry_of(window).is_none() || !window.is_alive() {
                continue;
            }
            let job = ArrangeJob::Hive {
                switch: switch.number,
                step,
            };
            if self.send_arrangement(window, job) {
                switch.waiting += 1;
            }
        }
    }
}
