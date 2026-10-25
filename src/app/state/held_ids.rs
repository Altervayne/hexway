//! The record ids no new record may take: every id a step of any history
//! still holds, and every id `trust.ini` or this session's trust names.
//! Start's, the bar's and the settings window's histories all walk the one
//! `settings.ini`, so an id one of them could bring back is taken for all of
//! them, and a stale trust entry never meets a new record by name.

// -- Crate Imports --
use super::AppState;
use crate::config::{EditLabel, History, TrustFile};
use crate::ui::copy::Phrase;

impl AppState {
    /// Every record id a new record may not take.
    pub(super) fn held_ids(&self) -> Vec<String> {
        HeldSources {
            start: &self.start_history,
            bar: &self.windows.bar_history,
            settings: &self.settings_app.history,
            trust: &self.runs.trust,
            session_trust: &self.runs.session_trust,
        }
        .ids()
    }
}

/// Everything that holds record ids a new record may not take.
pub(super) struct HeldSources<'a> {
    pub(super) start: &'a History<EditLabel>,
    pub(super) bar: &'a History<Phrase>,
    pub(super) settings: &'a History<Phrase>,
    pub(super) trust: &'a TrustFile,
    pub(super) session_trust: &'a TrustFile,
}

impl HeldSources<'_> {
    /// Every id they hold, each once.
    pub(super) fn ids(&self) -> Vec<String> {
        united([
            self.start.held_ids(),
            self.bar.held_ids(),
            self.settings.held_ids(),
            self.trust.record_ids(),
            self.session_trust.record_ids(),
        ])
    }
}

/// The ids of every list, each once, lower case.
pub(super) fn united(lists: impl IntoIterator<Item = Vec<String>>) -> Vec<String> {
    let mut held: Vec<String> = lists
        .into_iter()
        .flatten()
        .map(|id| id.to_ascii_lowercase())
        .collect();
    held.sort_unstable();
    held.dedup();
    held
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::{HeldSources, united};
    use crate::config::TrustFile;
    use crate::config::{
        History, IdSource, Step, StoreOperation, TileTarget, pin_to_bar, store_from_text,
    };
    use crate::ui::copy::Phrase;

    /// Ids in the order given: the held one first, then a free one.
    struct Planned(Vec<u64>);

    impl IdSource for Planned {
        fn next_value(&mut self) -> u64 {
            self.0.remove(0)
        }
    }

    /// The ids a history holds after a step that removed the pin `id`.
    fn removal_held<Label: crate::config::StepLabel>(id: &str, label: Label) -> Vec<String> {
        let store = store_from_text(&format!("[pin.{id}]\norder = 1\ntarget = app:x\n"));
        let removal = StoreOperation::RemoveRecord {
            section: format!("pin.{id}"),
        };
        let (_, changes) = store.with_operations(&[removal]).expect("it applies");
        let mut history: History<Label> = History::new();
        history.record(Step { label, changes });
        history.held_ids()
    }

    fn drawn_against(held: &[String]) -> String {
        let (_, operations) = pin_to_bar(
            &store_from_text(""),
            &TileTarget::App("y".to_owned()),
            None,
            0,
            &mut Planned(vec![0x2a, 0x2b]),
            held,
        )
        .expect("a pin");
        match &operations[0] {
            StoreOperation::InsertRecord { section, .. } => section.clone(),
            other => panic!("{other:?}"),
        }
    }

    #[test]
    fn every_source_adds_its_ids_trust_and_session_trust_included() {
        let empty = History::new();
        let bar = History::new();
        let settings = History::new();
        let mut trust = TrustFile::default();
        trust.trust("command.0000002a", "f");
        let mut session_trust = TrustFile::default();
        session_trust.trust("routine.0000002b", "f");
        let none = TrustFile::default();
        let sources = HeldSources {
            start: &empty,
            bar: &bar,
            settings: &settings,
            trust: &trust,
            session_trust: &none,
        };
        assert_eq!(sources.ids(), ["0000002a"]);
        let sources = HeldSources {
            trust: &none,
            session_trust: &session_trust,
            ..sources
        };
        assert_eq!(sources.ids(), ["0000002b"]);
    }

    #[test]
    fn an_id_held_only_by_the_bar_history_is_never_drawn() {
        let bar = removal_held("0000002a", "Unpin".to_owned());
        let held = united([Vec::new(), bar, Vec::new()]);
        assert_eq!(drawn_against(&held), "pin.0000002b");
    }

    #[test]
    fn an_id_held_only_by_the_settings_history_or_trust_is_never_drawn() {
        let settings = removal_held("0000002a", Phrase::new(crate::ui::settings_copy::SAVED));
        assert_eq!(drawn_against(&united([settings])), "pin.0000002b");
        let trust = vec!["0000002A".to_owned()];
        assert_eq!(drawn_against(&united([trust])), "pin.0000002b");
        assert_eq!(drawn_against(&united([Vec::new()])), "pin.0000002a");
    }
}
