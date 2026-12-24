//! The installed apps, kept on the UI thread from the apps worker's
//! enumerations, and the shells found beside each, which the settings'
//! Terminal row lists. The first one runs at startup; the shell's change reports
//! start a 1.5 s settle and then another; Start opening with a list older than
//! two minutes asks for one too, which catches the packaged apps no report
//! covers. No cache file: tiles never need the list to draw or launch. An app
//! is "New" when it appeared after the first enumeration of the session and
//! has not been opened since, and only a complete enumeration may ever say an
//! app is gone. Pins and tiles whose app left the list show what stands in
//! for it (`shown_apps`), from each list and the names their programs give
//! themselves (`program_names`), which a change and each new list read again;
//! the person may point one at the app now listed (`update_target`), and open
//! the folder of the program a button stands for (`slot_location`). A stored
//! pin or tile of a program a listed app runs is pointed at it (`pin_heal`).

// Submodules.
#[cfg(test)]
mod apps_list_tests;
pub(super) mod program_names;
pub(super) mod module_apps;
mod pin_heal;
mod shown_apps;
mod slot_location;
mod update_target;

// -- Std Imports --
use std::sync::atomic::AtomicBool;
use std::time::{Duration, Instant};

// -- Crate Imports --
use super::AppState;
use super::timers::{APPS_SETTLE_DELAY, APPS_SETTLE_TIMER};
use crate::app::request_worker::{OutcomeQueue, RequestWorker, ServeOrder, outcome_queue, take_outcomes};
use crate::app::windows::app_lookup::AppLookup;
use crate::app::windows::program_cache::{SharedProgramCache, held};
use crate::config::{TileTarget, expand_environment_variables};
use crate::error::Error;
use crate::locale::folded_text;
use crate::platform::{DetectedShells, EnumerationEnd, InstalledApp, SystemEvent, detect_shells, enumerate_installed_apps};

/// A list older than this is refreshed when Start opens.
const STALE_AFTER: Duration = Duration::from_secs(120);

/// One enumeration's result, and the shells found beside it.
pub(in crate::app) type AppsOutcome = (Result<Vec<InstalledApp>, EnumerationEnd>, DetectedShells);

/// The apps worker and the queue it answers through.
pub(in crate::app) struct AppsWorker {
    pub(in crate::app) worker: RequestWorker<()>,
    pub(in crate::app) outcomes: OutcomeQueue<AppsOutcome>,
}

/// What the UI thread knows of the installed apps.
#[derive(Default)]
pub(super) struct InstalledApps {
    apps: Vec<InstalledApp>,
    /// A complete enumeration landed.
    known: bool,
    /// The parsing names of the session's first list: nothing in it is New.
    first: Option<Vec<String>>,
    /// The apps opened from Start since they appeared.
    opened: Vec<String>,
    refreshed_at: Option<Instant>,
    in_flight: bool,
    /// A change settled while a list was being made: make another once it
    /// lands, since that one may predate the change.
    again: bool,
    /// The shells found with the last list; none until one lands.
    pub(super) shells: Option<DetectedShells>,
    /// What programs say about themselves, shared with the imagery worker.
    pub(super) programs: SharedProgramCache,
    /// The session healed its stored pins on its first complete list.
    pins_healed: bool,
}

impl InstalledApps {
    /// Every installed app, as last listed.
    pub(super) fn list(&self) -> &[InstalledApp] {
        &self.apps
    }

    /// Whether a complete list has arrived.
    pub(super) fn is_known(&self) -> bool {
        self.known
    }

    /// The name of the installed app with `parsing_name`, its `%VAR%`
    /// expanded, if it is listed.
    pub(super) fn app_name(&self, parsing_name: &str) -> Option<String> {
        let parsing_name = expand_environment_variables(parsing_name);
        self.apps
            .iter()
            .find(|app| app.parsing_name.eq_ignore_ascii_case(&parsing_name))
            .map(|app| app.display_name.clone())
    }
}

fn serve(_: (), stop: &AtomicBool) -> AppsOutcome {
    (enumerate_installed_apps(stop), detect_shells())
}

impl AppState {
    /// Start the apps worker and ask for the first list.
    pub(super) fn spawn_apps_worker(&mut self) -> Result<(), Error> {
        let outcomes = outcome_queue();
        let poster = self.host.handle().worker_poster();
        let worker = RequestWorker::spawn(
            "apps",
            ServeOrder::InOrder,
            std::sync::Arc::clone(&outcomes),
            move || {
                if let Err(error) = poster.post_signal(SystemEvent::WorkResultsReady) {
                    eprintln!("hexway: the app list could not be reported: {error}");
                }
            },
            serve,
        )
        .map_err(crate::app::Error::from)?;
        self.workers.apps = Some(AppsWorker { worker, outcomes });
        self.request_app_list();
        Ok(())
    }

    /// Ask for a fresh list, unless one is already being made.
    pub(super) fn request_app_list(&mut self) {
        if self.apps.in_flight {
            return;
        }
        let sent = self
            .workers
            .apps
            .as_ref()
            .is_some_and(|apps| apps.worker.request(()));
        self.apps.in_flight = sent;
    }

    /// The shell reported a change: enumerate again once it settles.
    pub(super) fn on_apps_folder_changed(&mut self) {
        self.forget_unavailable_icons();
        held(&self.apps.programs).look_again();
        if let Err(error) = self
            .host
            .handle()
            .start_interval_timer(APPS_SETTLE_TIMER, APPS_SETTLE_DELAY)
        {
            eprintln!("hexway: the app list will refresh when Start opens: {error}");
        }
    }

    /// The settle after a change ended.
    pub(super) fn on_apps_settled(&mut self) {
        self.host.handle().stop_timer(APPS_SETTLE_TIMER);
        self.apps.again = self.apps.in_flight;
        self.request_app_list();
    }

    /// Start opens: refresh a list that has grown old.
    pub(super) fn refresh_stale_app_list(&mut self) {
        let stale = self
            .apps
            .refreshed_at
            .is_none_or(|at| at.elapsed() >= STALE_AFTER);
        if stale {
            self.request_app_list();
        }
    }

    /// Take the worker's lists: keep the newest complete one, and hand it to
    /// Start.
    pub(super) fn drain_app_lists(&mut self) {
        let Some(apps) = &self.workers.apps else {
            return;
        };
        let outcomes = take_outcomes(&apps.outcomes);
        if outcomes.is_empty() {
            return;
        }
        self.apps.in_flight = false;
        if std::mem::take(&mut self.apps.again) {
            self.request_app_list();
        }
        let mut landed = false;
        let mut failed = false;
        let mut shells_changed = false;
        for (outcome, shells) in outcomes {
            shells_changed |= self.apps.shells.as_ref() != Some(&shells);
            self.apps.shells = Some(shells);
            match outcome {
                Ok(mut list) => {
                    sort_apps(&mut list);
                    if self.apps.first.is_none() {
                        self.apps.first = Some(list.iter().map(|app| app.parsing_name.to_lowercase()).collect());
                    }
                    self.apps.apps = list;
                    self.apps.known = true;
                    self.apps.refreshed_at = Some(Instant::now());
                    landed = true;
                }
                Err(EnumerationEnd::Failed(code)) => {
                    failed = true;
                    eprintln!("hexway: the installed apps could not be listed (hresult 0x{code:08X})");
                }
                Err(EnumerationEnd::Stopped) => {}
            }
        }
        if shells_changed {
            self.refresh_settings_window();
        }
        if failed && !landed {
            self.release_awaiting_app_icons();
        }
        if landed {
            let first_list = !self.icons.prefetched;
            super::icon_trace::milestone(super::icon_trace::Milestone::AppsListLanded);
            self.windows.lookup = AppLookup::new(&self.apps.apps);
            self.ask_awaiting_app_icons();
            self.request_program_names(true);
            self.refresh_window_lists();
            self.hand_apps_to_start();
            self.refresh_ring();
            self.start_routine_waiting_for_apps(true);
            self.heal_pins_on_first_list();
            if first_list {
                self.prefetch_first_page_icons();
            }
        }
    }

    /// An app opened from Start is no longer New.
    pub(super) fn note_app_opened(&mut self, target: &TileTarget) {
        let TileTarget::App(name) = target else {
            return;
        };
        let name = name.to_lowercase();
        if !self.apps.opened.contains(&name) {
            self.apps.opened.push(name);
            self.hand_apps_to_start();
        }
    }
}

/// The apps in All apps' order: by name as the search folds it, so an accented
/// name sorts with its plain letter, then by name as written, then by id.
pub(super) fn sort_apps(list: &mut [InstalledApp]) {
    list.sort_by_cached_key(|app| {
        let name = app.display_name.clone();
        (folded_text(&name), name, app.parsing_name.clone())
    });
}
