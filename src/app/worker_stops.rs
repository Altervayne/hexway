//! The supervisor's workers stopped within one budget: every one is told
//! first, then each is waited for, so a launch held by an unanswered
//! elevation prompt or a hung shell handler delays exit by at most the stop
//! deadline, never forever. The settings writer is waited for first, until
//! the writers' deadline; a save it leaves unfinished is cut before its
//! rename, so the file stays as it was. The sampler and the folder watches
//! stop with the rest, so none is waited for as its field drops. The update
//! worker holds nothing of the person's: a download it leaves is cleared at
//! the next start.

// -- Std Imports --
use std::time::Instant;

// -- Crate Imports --
use super::quit_bound::StopBudget;
use super::workers::WorkerSupervisor;

impl WorkerSupervisor {
    /// Tell every worker to stop, without waiting.
    pub(in crate::app) fn signal_stops(&mut self) {
        if let Some(settings_writer) = &self.settings_writer {
            settings_writer.signal_stop();
        }
        if let Some(metrics) = &mut self.metrics {
            metrics.signal_stop();
        }
        let watches = self.settings_watch.iter_mut().chain(self.agenda_watch.iter_mut().map(|(_, watch)| watch));
        watches.for_each(|watch| watch.signal_stop());
        if let Some(launcher) = &self.launcher {
            launcher.worker.signal_stop();
        }
        if let Some(apps) = &self.apps {
            apps.worker.signal_stop();
        }
        if let Some(imagery) = &self.imagery {
            imagery.signal_stop();
        }
        if let Some(icon_cache) = &self.icon_cache {
            icon_cache.signal_stop();
        }
        if let Some(window_facts) = &self.window_facts {
            window_facts.worker.signal_stop();
        }
        if let Some(jump_lists) = &self.jump_lists {
            jump_lists.worker.signal_stop();
        }
        if let Some(app_menus) = &self.app_menus {
            app_menus.worker.signal_stop();
        }
        if let Some(arranger) = &self.arranger {
            arranger.worker.signal_stop();
        }
        if let Some(setup_io) = &self.setup_io {
            setup_io.worker.signal_stop();
        }
        if let Some(sign_in) = &self.sign_in {
            sign_in.worker.signal_stop();
        }
        if let Some(agenda) = &self.agenda {
            agenda.worker.signal_stop();
        }
        if let Some(sound) = &self.sound {
            sound.signal_stop();
        }
        if let Some(network) = &self.network {
            network.signal_stop();
        }
        if let Some(media) = &self.media {
            media.signal_stop();
        }
        if let Some(indicators) = &self.indicators {
            indicators.signal_stop();
        }
        if let Some(shelf_copies) = &self.shelf_copies {
            shelf_copies.signal_stop();
        }
        if let Some(update) = &self.update {
            update.signal_stop();
        }
    }

    /// Wait for every worker told to stop, against `budget`: the settings
    /// writer first, then the rest by the shared deadline.
    pub(in crate::app) fn finish_by(&mut self, budget: &mut StopBudget) {
        if let Some(settings_writer) = &mut self.settings_writer {
            settings_writer.finish_by(budget.writer_deadline(Instant::now()));
        }
        let deadline = budget.deadline();
        if let Some(metrics) = &mut self.metrics {
            metrics.finish_by(deadline);
        }
        let watches = self.settings_watch.iter_mut().chain(self.agenda_watch.iter_mut().map(|(_, watch)| watch));
        watches.for_each(|watch| {
            watch.finish_by(deadline);
        });
        if let Some(launcher) = &mut self.launcher {
            launcher.worker.finish_by(deadline);
        }
        if let Some(apps) = &mut self.apps {
            apps.worker.finish_by(deadline);
        }
        if let Some(imagery) = &mut self.imagery {
            imagery.finish_by(deadline);
        }
        if let Some(icon_cache) = &mut self.icon_cache {
            icon_cache.finish_by(deadline);
        }
        super::state::milestone(super::state::Milestone::Quit);
        if let Some(window_facts) = &mut self.window_facts {
            window_facts.worker.finish_by(deadline);
        }
        if let Some(jump_lists) = &mut self.jump_lists {
            jump_lists.worker.finish_by(deadline);
        }
        if let Some(app_menus) = &mut self.app_menus {
            app_menus.worker.finish_by(deadline);
        }
        if let Some(arranger) = &mut self.arranger {
            arranger.worker.finish_by(deadline);
        }
        if let Some(setup_io) = &mut self.setup_io {
            setup_io.worker.finish_by(deadline);
        }
        if let Some(sign_in) = &mut self.sign_in {
            sign_in.worker.finish_by(deadline);
        }
        if let Some(agenda) = &mut self.agenda {
            agenda.worker.finish_by(deadline);
        }
        if let Some(sound) = &mut self.sound {
            sound.finish_by(deadline);
        }
        if let Some(network) = &mut self.network {
            network.finish_by(deadline);
        }
        if let Some(media) = &mut self.media {
            media.finish_by(deadline);
        }
        if let Some(indicators) = &mut self.indicators {
            indicators.finish_by(deadline);
        }
        if let Some(shelf_copies) = &mut self.shelf_copies {
            shelf_copies.finish_by(deadline);
        }
        if let Some(update) = &mut self.update {
            update.finish_by(deadline);
        }
    }
}
