//! Whether Hexway looks for updates, as the person answered in Setup: the
//! install record carries the answer, and the installed Hexway makes it the
//! setting once, on its first start or, when no `settings.ini` exists yet, as
//! Get started ends. A no also turns off a yes left from before the install; a
//! yes never turns on what was turned off. The answer is done with, and
//! `state.ini` remembers for which install, once the settings hold it, or as
//! soon as the person changes the setting: their choice stands from then on.

// -- Crate Imports --
use super::super::AppState;
use crate::app::settings_writer::WriterCommand;
use crate::app::uninstall::{installed_record, is_installed_copy};
use crate::config::{InstallRecord, StoreOperation, StoreSource};
use crate::ui::copy::Phrase;
use crate::ui::settings_copy as copy;

/// An answer Setup carried that is not done with.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(in crate::app::state) struct SetupAnswer {
    look: bool,
    /// When the install it was given with was made.
    of: i64,
    /// What the setting was once this Hexway had looked at the answer.
    left_at: Option<bool>,
}

impl SetupAnswer {
    /// The answer `record` carries, unless it is the one `answered` for.
    fn carried(record: &InstallRecord, answered: Option<i64>, setting: Option<bool>) -> Option<SetupAnswer> {
        let of = record.installed_at.unwrap_or_default();
        let look = record.look_for_updates.filter(|_| answered != Some(of))?;
        Some(SetupAnswer { look, of, left_at: setting })
    }

    /// What to write over a `setting`, `None` when it stands.
    fn over(self, setting: Option<bool>) -> Option<bool> {
        let stands = matches!((setting, self.look), (Some(false), _) | (Some(true), true));
        (!stands).then_some(self.look)
    }
}

impl AppState {
    /// Take the answer Setup carried, once the settings writer runs. On a first
    /// run it waits for the end of Get started.
    pub(in crate::app::state) fn take_updates_answer(&mut self) {
        if self.role.is_module() || !is_installed_copy() {
            return;
        }
        let (answered, setting) = (self.screens.state.updates_answered, self.updates_setting());
        self.screens.updates_answer = installed_record().and_then(|record| SetupAnswer::carried(&record, answered, setting));
        if self.settings.session.store().source() != StoreSource::Absent {
            self.keep_updates_answer();
        }
    }

    /// Write the answer as the setting when it changes it, as a step the
    /// history names. It is done with once a later start finds it saved.
    pub(super) fn keep_updates_answer(&mut self) {
        // None while the change below applies, which is not the person's.
        let Some(answer) = self.screens.updates_answer.take() else {
            return;
        };
        let Some(on) = answer.over(self.updates_setting()) else {
            return self.end_updates_answer(answer);
        };
        let operation = StoreOperation::SetKey {
            section: "updates".to_owned(),
            key: "check".to_owned(),
            value: if on { "on" } else { "off" }.to_owned(),
        };
        self.commit_settings_change(Phrase::new(copy::STEP_UPDATES_FROM_SETUP), vec![operation], None, None);
        self.screens.updates_answer = Some(SetupAnswer { left_at: self.updates_setting(), ..answer });
    }

    /// After any change of the settings: one of this setting is the person's
    /// own, and ends the answer.
    pub(in crate::app::state) fn follow_updates_choice(&mut self) {
        let setting = self.updates_setting();
        if let Some(answer) = self.screens.updates_answer.take_if(|answer| answer.left_at != setting) {
            self.end_updates_answer(answer);
        }
    }

    fn end_updates_answer(&mut self, answer: SetupAnswer) {
        self.screens.state.updates_answered = Some(answer.of);
        if let (Some(writer), Some(path)) = (&self.workers.settings_writer, &self.screens.state_path) {
            let _ = writer.command_sender().send(WriterCommand::UpdatesAnswered(path.clone(), answer.of));
        }
    }

    /// What `settings.ini` says of looking for updates.
    fn updates_setting(&self) -> Option<bool> {
        self.settings.session.store().look().updates.check
    }
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::SetupAnswer;
    use crate::config::InstallRecord;

    fn record(look_for_updates: Option<bool>) -> InstallRecord {
        InstallRecord { look_for_updates, installed_at: Some(7), ..InstallRecord::default() }
    }

    #[test]
    fn an_answer_is_carried_until_it_is_done_with_and_none_is_no_yes() {
        assert_eq!(SetupAnswer::carried(&record(None), None, None), None, "never asked");
        assert!(SetupAnswer::carried(&record(Some(true)), None, None).is_some());
        assert_eq!(SetupAnswer::carried(&record(Some(true)), Some(7), None), None, "done with");
        assert!(SetupAnswer::carried(&record(Some(true)), Some(6), None).is_some(), "another install's");
    }

    #[test]
    fn a_yes_never_turns_on_what_was_turned_off_and_a_no_turns_off_a_yes_from_before() {
        let over = |look, setting| SetupAnswer { look, ..SetupAnswer::default() }.over(setting);
        assert_eq!([None, Some(false), Some(true)].map(|setting| over(true, setting)), [Some(true), None, None]);
        assert_eq!([None, Some(false), Some(true)].map(|setting| over(false, setting)), [Some(false), None, Some(false)]);
    }
}
