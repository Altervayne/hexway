//! The one reconcile: every bar put right against a fresh enumeration and the
//! settings as they resolve now. A display change and a settings change both
//! run it, so a bar moves, re-docks, swaps its form, or goes the same way
//! whatever asked. A settings change that lands while the displays settle, or
//! while the render device is lost, applies its look at once and leaves the
//! structure to the reconcile that follows.

// -- Crate Imports --
use super::AppState;
use super::bar_instance::BarInstance;
use super::bar_plan::{BarFate, ExistingBar, plan_bars};
use super::bar_spec::BarSpec;
use super::screens::KnownScreen;
use super::settings_effects::{StartFate, bars_change, start_fate, start_look_of};
use super::topology::is_render_failure;
use crate::config::EffectiveBar;
use crate::platform::enumerate_monitors;

/// What asked for a reconcile.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum ReconcileCause {
    /// The displays changed, or a lost device put a reconcile off: every bar
    /// that stays re-asserts from fresh bounds.
    DisplayChange,
    /// The settings changed: a bar that stays re-docks only when its edge or
    /// band changed.
    SettingsChange,
}

// ################
// # Live changes #
// ################

impl AppState {
    /// Apply what the settings resolve to now, after a commit or a change on
    /// disk.
    pub(super) fn apply_settings_change(&mut self) {
        if self.topology_settling || self.render_device_lost {
            self.reconcile_owed = true;
            if let Ok(monitors) = enumerate_monitors() {
                let known = self.known_screens(&monitors);
                self.refresh_settings(&known);
            }
            if !self.render_device_lost {
                for bar_instance in &self.bars {
                    bar_instance.handle.invalidate_all();
                }
            }
            return;
        }
        self.reconcile(ReconcileCause::SettingsChange);
        self.apply_language();
        self.after_status_settings();
        self.apply_start_picture();
        self.sync_hotkeys();
        self.read_motion_settings();
        self.refresh_settings_window();
    }

    /// Resolve the settings against `screens`, respawning the metrics worker
    /// when its interval changed. Returns whether the look changed.
    pub(super) fn refresh_settings(&mut self, screens: &[KnownScreen]) -> bool {
        let previous_interval = self.settings.effective.monitoring.sample_interval;
        let previous_net = self.settings.net;
        let look_changed = self
            .settings
            .resolve(screens, self.main_screen.as_ref(), self.start_hotkey_held());
        if self.settings.effective.monitoring.sample_interval != previous_interval {
            self.respawn_metrics_worker();
        }
        self.say_start_net(previous_net);
        look_changed
    }
}

// #############
// # Reconcile #
// #############

impl AppState {
    /// Put every bar right: drop the bars whose screen lost its bar or its
    /// monitor, re-style and re-dock the ones that stay, then build the bars a
    /// screen gained. Dropping first frees the space the survivors' query then
    /// sees. Every bar that changed draws at once, so a staged surface is never
    /// left undrawn and hit-testing never lags the window. Start hides first
    /// when its anchor bar may move or go or its look changes, and is placed
    /// again last when the app it opened over left exclusive fullscreen. An
    /// enumeration that fails or reports no monitor keeps every bar: sleeping
    /// displays and a Remote Desktop switch can report nothing for a moment.
    pub(super) fn reconcile(&mut self, cause: ReconcileCause) {
        self.reconcile_owed = false;
        let (start_look, palette) = (start_look_of(&self.settings.effective), self.settings.palette);
        let monitors = match enumerate_monitors() {
            Ok(monitors) if !monitors.is_empty() => monitors,
            Ok(_) => {
                eprintln!("hexway: no monitor reported; keeping every bar");
                return;
            }
            Err(error) => {
                eprintln!("hexway: monitor enumeration failed: {error}; keeping every bar");
                return;
            }
        };
        let screens = self.known_screens(&monitors);
        let look_changed = self.refresh_settings(&screens);

        let plan = {
            let existing: Vec<ExistingBar> = self
                .bars
                .iter()
                .map(|bar_instance| ExistingBar {
                    monitor_device_name: &bar_instance.monitor_device_name,
                    clues: &bar_instance.screen_clues,
                })
                .collect();
            plan_bars(&existing, &screens, &self.settings.effective.bars)
        };
        let specs: Vec<BarSpec> = self.bars.iter().map(|bar| bar.spec).collect();
        let bars_change = bars_change(&specs, &plan, (&self.settings.effective, self.status.power.battery_present()));
        let restyles_start = start_look != start_look_of(&self.settings.effective);
        let displays = self.displays_for(cause);
        let recolours = palette != self.settings.palette;
        let start = start_fate(displays, bars_change, restyles_start, recolours);
        self.follow_start_fate(start);

        let mut survivors = Vec::with_capacity(self.bars.len());
        for (bar_instance, fate) in std::mem::take(&mut self.bars).into_iter().zip(plan.existing) {
            match fate {
                BarFate::Keep { monitor_index, bar } => {
                    survivors.push((bar_instance, monitor_index, bar));
                }
                // Dropping releases the reservation, then destroys the window.
                BarFate::Remove => drop(bar_instance),
            }
        }
        let mut touched = Vec::with_capacity(survivors.len());
        for (bar_instance, monitor_index, bar) in &mut survivors {
            let spec = BarSpec::from_effective(bar, &self.settings.effective, self.status.power.battery_present());
            let change = match bar_instance.restyle(spec) {
                Ok(change) => change,
                Err(error) => {
                    // The bar keeps its old spec; the owed reconcile tries again.
                    self.reconcile_owed = true;
                    self.note_render_failure("bar restyle failed", &error);
                    touched.push(true);
                    continue;
                }
            };
            let redock = cause == ReconcileCause::DisplayChange || change.redock;
            if redock {
                // The window's own DPI, not the monitor's: when the window's
                // `WM_DPICHANGED` arrives later, its resize must still see a DPI
                // change, or it only resizes the surface and leaves the bar off
                // its reservation.
                let dpi = bar_instance.handle.dpi();
                let bounds = screens[*monitor_index].monitor.bounds;
                if let Err(error) = bar_instance.reassert_at(bounds, dpi) {
                    self.note_render_failure("surface resize failed", &error);
                }
            }
            touched.push(redock || change.is_any());
        }
        self.bars = survivors.into_iter().map(|(bar_instance, _, _)| bar_instance).collect();
        for (index, was_touched) in touched.into_iter().enumerate() {
            if was_touched {
                self.draw_bar_now(index);
            } else if look_changed {
                self.bars[index].handle.invalidate_all();
            }
        }
        for bar in plan.add {
            // A lost device cannot back a new bar: the reconcile the recovery
            // runs builds it once the device is back.
            if self.render_device_lost {
                self.reconcile_owed = true;
                continue;
            }
            self.add_bar(&screens[bar.screen_index], &bar);
        }
        self.follow_pop_outs();
        // New bars, and new window list settings, need their lists.
        self.refresh_window_lists();
        self.after_bars_changed();
        self.refresh_start_rows();
        if start == StartFate::Refit {
            self.refit_start();
        }
        self.follow_notice_bars();
        self.offer_new_screen_notice();
        if recolours {
            self.repaint_with_palette(&palette);
        }
        // A re-dock re-fits a maximized settings window while the reconcile
        // waits on the shell, and that size change was dropped.
        self.sync_settings_window();
    }

    /// Build a bar a screen gained and draw it, a recording's red dot and
    /// History's on it from that first frame, with which they show. A failure is reported and
    /// skipped: the other bars stay up. A render failure goes to the
    /// device-lost check, and the bar is owed to the reconcile after recovery.
    fn add_bar(&mut self, screen: &KnownScreen, bar: &EffectiveBar) {
        let spec = BarSpec::from_effective(bar, &self.settings.effective, self.status.power.battery_present());
        match BarInstance::new(&self.render_device, screen, spec, self.catalog()) {
            Ok(mut bar_instance) => {
                bar_instance.bar.set_recording(self.screen_tool.shows_dot());
                bar_instance.bar.set_history_unseen(self.history_unseen());
                self.bars.push(bar_instance);
                self.draw_bar_now(self.bars.len() - 1);
            }
            Err(error) if is_render_failure(&error) => {
                self.reconcile_owed = true;
                self.note_render_failure("bar surface creation failed", &error);
            }
            Err(error) => eprintln!("hexway: bar for {} could not be built: {error}", screen.monitor.device_name),
        }
    }

    /// Draw one bar now, in the handler that changed it, instead of waiting for
    /// a paint. A bar not yet on screen shows with the first frame that draws;
    /// one whose frame fails stays hidden, and the clock tries it again.
    pub(super) fn draw_bar_now(&mut self, index: usize) {
        if self.render_device_lost {
            return;
        }
        let bar_instance = &mut self.bars[index];
        // A hidden popped-out bar draws when it next shows.
        if bar_instance.pop.as_ref().is_some_and(|pop| pop.is_hidden()) {
            bar_instance.repaint_owed = true;
            self.follow_start_slice(index);
            return;
        }
        match bar_instance.draw(&self.render_device, &self.settings.palette, self.motion_scale) {
            Ok(()) if !bar_instance.shown => {
                bar_instance.window.show();
                bar_instance.shown = true;
            }
            // Islands that grew or shrank take the pointer where they now are,
            // and an island that came or went hides as the others do.
            Ok(()) if bar_instance.pop.is_some() => {
                self.follow_island_layers(index);
                self.apply_pop_region(index);
            }
            Ok(()) => {}
            Err(error) => self.note_render_failure("frame draw failed", &error),
        }
        self.follow_bar_pictures(index);
        self.follow_list_anchors(index);
    }
}
