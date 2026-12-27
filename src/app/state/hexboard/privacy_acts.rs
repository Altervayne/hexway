//! What the panel changes of what is kept and shown: the pause, whether
//! previews are hidden, the answer about the items past the limits, and what
//! the lines under its head say. A pause holds at once, even where it could
//! not be saved.

// -- Std Imports --
use std::time::Duration;

// -- Crate Imports --
use super::super::AppState;
use super::super::start_actions::BoardOffer;
use super::panel_feed::board_clock;
use super::history_model::Standing;
use super::person_acts::PersonAct;
use super::store_host::limits_of;
use super::{moment, now};
use crate::config::{
    HexboardKey, HexboardStateChange, HidePreviews, PanelFilter, Pause, StoreCondition, StoreOperation, hexboard_state_path,
    hexboard_store_path, load_hexboard_state, save_hexboard_state,
};
use crate::hexboard::Limits;
use crate::locale::Catalog;
use crate::platform::clipboard_sequence;
use crate::ui::copy::{BOARD_HIDE_PREVIEWS, BOARD_KEEP_LIMITS, CLIPBOARD_OFF_NOTE, CLIPBOARD_WELCOME_NOTE, Phrase};
use crate::ui::settings_copy::{STEP_OFF, STEP_ON};
use crate::ui::{BoardNotes, BoardPause, QuickAction};

const HALF_HOUR: Duration = Duration::from_secs(30 * 60);

/// The pause `pause` asks for at `now`.
fn pause_from(pause: BoardPause, now: u64) -> Pause {
    let half_hour = HALF_HOUR.as_millis() as u64;
    match pause {
        BoardPause::HalfHour => Pause::Until(now + half_hour),
        BoardPause::Hour => Pause::Until(now + half_hour * 2),
        BoardPause::UntilResumed => Pause::On,
    }
}

/// What the eye sets, and what it is to go back to: `before` is what was set
/// as it last hid the previews.
fn toggled(set: HidePreviews, before: Option<HidePreviews>) -> (HidePreviews, Option<HidePreviews>) {
    match set {
        HidePreviews::Always => (before.unwrap_or(HidePreviews::Presenting), None),
        shown => (HidePreviews::Always, Some(shown)),
    }
}

/// Put back, of the limits `set`, the ones the question of `standing` is about,
/// as they were in force. One raised since stays.
fn limits_back(standing: &Standing, set: Limits) -> Vec<StoreOperation> {
    let Some(before) = standing.in_force else {
        return Vec::new();
    };
    let about = standing.about;
    // An age of 0 is no limit.
    let age = |days: u32| if days == 0 { u32::MAX } else { days };
    [
        (about.items && set.max_items < before.max_items, HexboardKey::MaxItems, u64::from(before.max_items)),
        (about.age && age(set.max_age_days) < age(before.max_age_days), HexboardKey::MaxAgeDays, u64::from(before.max_age_days)),
        (about.total && set.max_total_bytes < before.max_total_bytes, HexboardKey::MaxTotalMb, before.max_total_bytes >> 20),
    ]
    .into_iter()
    .filter(|(goes_back, ..)| *goes_back)
    .map(|(_, key, value)| key.operation(&value.to_string()))
    .collect()
}

impl AppState {
    pub(in crate::app::state) fn pause_board(&mut self, pause: BoardPause) {
        self.hexboard.asked_pause = Some(pause);
        self.set_board_pause(pause_from(pause, now()));
    }

    pub(in crate::app::state) fn resume_board(&mut self) {
        self.hexboard.asked_pause = None;
        self.set_board_pause(Pause::Off);
    }

    fn set_board_pause(&mut self, pause: Pause) {
        self.hexboard.hold_unsaved_pause(pause, moment());
        if save_state(HexboardStateChange::Pause(pause)) {
            self.hexboard.hold_unsaved_pause(Pause::Off, moment());
            self.hexboard.take_read_pause(pause, moment());
        }
        self.sync_hexboard();
    }

    /// What Start's results say of the clipboard history.
    pub(in crate::app::state) fn board_offer(&self) -> BoardOffer {
        let (side, settings) = (&self.hexboard, self.settings_app.hexboard.board_settings());
        let opens_here = !self.role.is_module() && side.answers_history(settings.clipboard_history, hexboard_store_path().is_some());
        let paused = side.paused_words(moment()).map(|paused| board_clock().paused_words(paused, self.catalog()));
        board_offer(self.catalog(), opens_here, side.shows_ask(&settings), side.records(&settings), paused)
    }

    /// Hide every preview, or show them as they were set before. While a
    /// presentation hides them they stay hidden.
    pub(super) fn toggle_board_hiding(&mut self) {
        let set = self.settings_app.hexboard.board_settings().hide_previews;
        if self.open_board_panel().is_some_and(|panel| panel.is_presenting()) {
            return;
        }
        let (wanted, before) = toggled(set, self.hexboard.board.shown_before);
        self.hexboard.board.shown_before = before;
        let step = if wanted == HidePreviews::Always { STEP_ON } else { STEP_OFF };
        let label = Phrase::new(step).with_copy("setting", BOARD_HIDE_PREVIEWS);
        self.commit_hexpick_change(label, vec![HexboardKey::HidePreviews.operation(wanted.token())], None);
        self.follow_board_hiding();
    }

    /// The items past the lowered limits go, or the limits before come back.
    pub(super) fn answer_held(&mut self, remove: bool) {
        let standing = self.hexboard.model.as_ref().map(|model| model.standing).filter(|_| !remove).unwrap_or_default();
        let set = limits_of(&self.settings_app.hexboard.board_settings());
        let operations = limits_back(&standing, set);
        if !operations.is_empty() {
            self.commit_hexpick_change(Phrase::new(BOARD_KEEP_LIMITS), operations, None);
        }
        self.hexboard.act(if remove { PersonAct::Agree(set) } else { PersonAct::Refuse }, moment());
    }

    /// How the history stands, for the lines under the panel's head.
    pub(super) fn board_notes(&self) -> BoardNotes {
        let side = &self.hexboard;
        let captures = side.records(&self.settings_app.hexboard.board_settings());
        let paused = side.paused_words(moment()).filter(|_| captures);
        let sequence = clipboard_sequence();
        let (standing, condition) = match &side.model {
            Some(model) => (model.standing, model.condition),
            None => (Standing::default(), StoreCondition::Read),
        };
        BoardNotes {
            off: !captures,
            setup_unfinished: side.waits_for_setup(),
            paused,
            withheld: side.withheld == Some(sequence),
            too_large: side.too_large.filter(|left| left.sequence == sequence).map(|left| left.bytes),
            in_use: standing.in_use,
            list_left: standing.list_left,
            unsaved: standing.unsaved || side.unsaved_pause.is_some_and(|pause| pause != Pause::Off),
            key_lost: standing.key_lost,
            rebuilt: condition == StoreCondition::Rebuilt,
            held: standing.held,
        }
    }

    /// The filter the panel opens on: the one it closed on, across runs.
    pub(super) fn board_filter(&mut self) -> PanelFilter {
        let board = &mut self.hexboard.board;
        if board.saved_filter.is_none() {
            board.filter = load_hexboard_state(hexboard_state_path().as_deref()).filter;
            board.saved_filter = Some(board.filter);
        }
        board.filter
    }

    /// The panel closed: its filter is kept for the next run.
    pub(super) fn save_board_filter(&mut self) {
        let board = &mut self.hexboard.board;
        if board.saved_filter.is_some_and(|saved| saved != board.filter) && save_state(HexboardStateChange::Filter(board.filter)) {
            board.saved_filter = Some(board.filter);
        }
    }
}

/// What Start says of a clipboard history that `records` or not, that `asks`
/// first, and that is `paused` in these words; `opens_here` when "Clipboard
/// history" opens Hexboard and not Windows' own.
fn board_offer(catalog: &Catalog, opens_here: bool, asks: bool, records: bool, paused: Option<String>) -> BoardOffer {
    let paused = paused.filter(|_| records);
    let act = match (records, &paused) {
        (false, _) => None,
        (true, None) => Some(QuickAction::PauseClipboard),
        (true, Some(_)) => Some(QuickAction::ResumeClipboard),
    };
    let off = if asks { CLIPBOARD_WELCOME_NOTE } else { CLIPBOARD_OFF_NOTE };
    let note = if records { paused } else { Some(catalog.text(off).to_owned()) };
    BoardOffer { note: note.filter(|_| opens_here), act }
}

/// Write `change` to the state's file. Returns whether it was written.
pub(super) fn save_state(change: HexboardStateChange) -> bool {
    let saved = hexboard_state_path().map(|path| save_hexboard_state(&path, change));
    match saved {
        Some(Ok(_)) => true,
        Some(Err(error)) => {
            eprintln!("hexway: Hexboard's state is not saved: {error}");
            false
        }
        None => false,
    }
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::{Standing, limits_back, pause_from, toggled};
    use crate::config::{HexboardKey, HidePreviews, Pause};
    use crate::hexboard::{AskedLimits, Limits};
    use crate::ui::BoardPause;

    #[test]
    fn a_pause_runs_for_the_time_asked_or_until_it_is_ended() {
        const MINUTE: u64 = 60_000;
        let now = 1_797_949_800_000;
        assert_eq!(pause_from(BoardPause::HalfHour, now), Pause::Until(now + 30 * MINUTE));
        assert_eq!(pause_from(BoardPause::Hour, now), Pause::Until(now + 60 * MINUTE));
        assert_eq!(pause_from(BoardPause::UntilResumed, now), Pause::On);
    }

    #[test]
    fn keep_them_puts_back_the_limits_asked_about_and_no_other() {
        let before = Limits { max_items: 500, max_age_days: 0, max_total_bytes: 512 << 20 };
        let set = Limits { max_items: 50, max_age_days: 7, max_total_bytes: 64 << 20 };
        let back = |about: AskedLimits, set: Limits| limits_back(&Standing { in_force: Some(before), about, ..Standing::default() }, set);
        let none = AskedLimits::default();
        assert!(back(none, set).is_empty());
        assert_eq!(back(AskedLimits { items: true, ..none }, set), [HexboardKey::MaxItems.operation("500")]);
        let both = AskedLimits { age: true, total: true, ..none };
        assert_eq!(back(both, set), [HexboardKey::MaxAgeDays.operation("0"), HexboardKey::MaxTotalMb.operation("512")]);
        let raised = Limits { max_items: 1000, ..before };
        assert!(back(AskedLimits { items: true, age: true, total: true }, raised).is_empty(), "changed since it was asked");
    }

    #[test]
    fn the_eye_hides_every_preview_and_goes_back_to_what_was_set() {
        for set in [HidePreviews::Never, HidePreviews::Presenting] {
            let (hidden, before) = toggled(set, None);
            assert_eq!((hidden, toggled(hidden, before)), (HidePreviews::Always, (set, None)));
        }
        assert_eq!(toggled(HidePreviews::Always, None).0, HidePreviews::Presenting, "set in the settings");
    }
}
