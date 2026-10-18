//! The first run: no `settings.ini` on disk. Hexway starts as usual and
//! opens its settings on Get started, writing nothing. The person's first
//! change writes the file as any change does; Done, or closing the window,
//! ends the first run and writes the fresh file when there still is none.
//! Start with Windows lives in the registry, read fresh and written only by
//! its switch. The takeover's facts are read before Get started opens, so the
//! Windows taskbar page it leads to knows at once whether the taskbar can be
//! replaced on this PC.

// -- Crate Imports --
use super::super::AppState;
use super::super::settings_lifecycle::SettingsOpening;
use crate::config::{Committed, Edit, LanguageSetting, SettingsSession, StoreSource, empty_start_page};
use crate::locale::Catalog;
use crate::platform::{SIGN_IN_RUN, hexway_command, read_run_value, starts_this_hexway, write_run_value};
use crate::ui::Page;
use crate::ui::copy::Phrase;
use crate::ui::settings_copy as copy;

/// The steps of a start that Get started and the Windows taskbar page rest
/// on.
pub(in crate::app::state) trait SetupSteps {
    /// Read this installation, Windows' build and the restore record's place.
    fn read_takeover(&mut self);
    /// Open Get started on a first run.
    fn offer_setup(&mut self);
    /// Put back a hold nobody gave back; take the taskbar's place again when
    /// kept here.
    fn start_takeover_now(&mut self);
    /// Hand an open settings window a fresh model.
    fn refresh_settings(&mut self);
}

/// Open Get started on a first run and start the takeover: its facts first,
/// and the settings window following whatever the takeover's start changed.
pub(in crate::app::state) fn open_setup_and_takeover(steps: &mut impl SetupSteps) {
    steps.read_takeover();
    steps.offer_setup();
    steps.start_takeover_now();
    steps.refresh_settings();
}

/// End a first run: the session's fresh-file commit when Get started was
/// open, `None` otherwise. The commit holds no file when one exists.
pub(in crate::app::state) fn end_first_run(
    get_started: &mut bool,
    session: &mut SettingsSession,
) -> Option<Committed> {
    std::mem::take(get_started).then(|| session.create_fresh_file())
}

/// Leave a first run unfinished: ending it afterwards writes nothing, and
/// the next start opens Get started again.
pub(in crate::app::state) fn leave_first_run(get_started: &mut bool) {
    *get_started = false;
}

impl SetupSteps for AppState {
    fn read_takeover(&mut self) {
        self.read_takeover_facts();
    }

    fn offer_setup(&mut self) {
        self.offer_get_started();
    }

    fn start_takeover_now(&mut self) {
        self.start_takeover();
    }

    fn refresh_settings(&mut self) {
        self.refresh_settings_window();
    }
}

impl AppState {
    /// Once started: with no `settings.ini` on disk, open Get started.
    pub(in crate::app::state) fn offer_get_started(&mut self) {
        if self.settings.session.store().source() != StoreSource::Absent {
            return;
        }
        self.show_get_started();
    }

    /// Show Get started: on the first run, or asked for again from About.
    pub(in crate::app::state) fn show_get_started(&mut self) {
        self.settings_app.get_started = true;
        self.open_settings(SettingsOpening::Requested);
        self.refresh_settings_window();
        self.with_view(|view| view.go_to(Page::GetStarted));
    }

    /// End Get started: the fresh file is written when there is none, and
    /// the page leaves the rail.
    pub(in crate::app::state) fn finish_get_started(&mut self) {
        let Some(committed) = end_first_run(&mut self.settings_app.get_started, &mut self.settings.session) else {
            return;
        };
        self.hand_to_writer(committed);
        self.keep_carried_language();
        self.refresh_settings_window();
        self.with_view(|view| view.go_to(Page::Appearance));
    }

    /// Write the language Setup carried as the setting, as the person
    /// choosing it in About would: a step the history names.
    fn keep_carried_language(&mut self) {
        let Some(tag) = self.language.take_carried() else {
            return;
        };
        let Some(step) = copy::LANGUAGE.step else {
            return;
        };
        let name = Catalog::bundled(tag).map_or(tag, Catalog::name);
        let label = Phrase::new(copy::STEP_CHOICE).with_copy("setting", step).with("choice", name);
        let operation = Edit::Language(LanguageSetting::Tag(tag.to_owned())).operation();
        self.commit_settings_change(label, vec![operation], None, None);
    }

    /// "Start empty instead": Start gets one empty page, as one step.
    pub(in crate::app::state) fn start_empty(&mut self) {
        let held = self.held_ids();
        let store = self.settings.session.store();
        let Some(operation) = empty_start_page(store, &mut self.record_ids, &held) else {
            return;
        };
        let label = Phrase::new(copy::STEP_START_EMPTY);
        self.commit_settings_change(label, vec![operation], None, None);
        self.refresh_start_layout(Default::default());
    }

    /// Whether this Hexway starts with Windows: the `Run` value names this
    /// very program, not another copy. `None` when the registry says nothing
    /// readable.
    pub(in crate::app::state) fn starts_with_windows(&self) -> Option<bool> {
        read_run_value(SIGN_IN_RUN)
            .ok()
            .map(|value| value.is_some_and(|command| starts_this_hexway(&command)))
    }

    /// Turn Start with Windows on or off.
    pub(in crate::app::state) fn set_start_with_windows(&mut self, on: bool) {
        let command = if on { hexway_command() } else { None };
        if on && command.is_none() {
            eprintln!("hexway: Hexway's own path is unknown, so it cannot start with Windows");
            return;
        }
        if let Err(error) = write_run_value(SIGN_IN_RUN, command.as_deref()) {
            eprintln!("hexway: Start with Windows was not changed: {error}");
        }
        self.refresh_settings_window();
    }
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::{SetupSteps, open_setup_and_takeover};

    /// A start that records each step, and what Get started would find.
    #[derive(Default)]
    struct Start {
        steps: Vec<&'static str>,
        takeover_read: bool,
        /// Whether the Windows taskbar page knew its facts when Get started
        /// opened.
        page_knew: Option<bool>,
    }

    impl SetupSteps for Start {
        fn read_takeover(&mut self) {
            self.takeover_read = true;
            self.steps.push("read the takeover");
        }

        fn offer_setup(&mut self) {
            self.page_knew = Some(self.takeover_read);
            self.steps.push("get started");
        }

        fn start_takeover_now(&mut self) {
            self.steps.push("start the takeover");
        }

        fn refresh_settings(&mut self) {
            self.steps.push("refresh settings");
        }
    }

    #[test]
    fn on_a_first_run_get_started_opens_with_the_takeovers_facts_read() {
        let mut start = Start::default();
        open_setup_and_takeover(&mut start);
        assert_eq!(start.page_knew, Some(true), "the page can offer Replace the Windows taskbar");
        assert_eq!(
            start.steps,
            ["read the takeover", "get started", "start the takeover", "refresh settings"],
            "the settings window follows what the takeover's start changed"
        );
    }
}
