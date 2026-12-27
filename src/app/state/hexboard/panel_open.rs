//! The clipboard history's panel in the application: it opens from Start's
//! item where Start stands, or by its shortcut, over the window that was in front, which is
//! remembered before Hexway takes the focus and gets the paste. Until the
//! person has answered it asks first, and nothing is recorded before a yes.
//! Another surface, a click elsewhere, a lock or a change of the displays
//! closes it.

// -- Std Imports --
use std::time::Instant;

// -- Crate Imports --
use super::super::AppState;
use super::super::start_hotkey::screen_under;
use super::super::start_lifecycle::StartSource;
use super::super::status::StatusKind;
use super::paste_glue::LINE_SHOWN;
use super::panel_feed::board_clock;
use crate::app::input_words::start_key_event;
use crate::config::{BarModule, HotkeySetting, hexboard_store_path};
use crate::platform::{ForeignWindow, Key, KeyEvent, PhysicalPoint, SystemPanel, WindowHandle, double_click_time, typed_key_is_held};
use crate::render::{LogicalPoint, LogicalRect};
use crate::ui::copy::{BOARD_FIRST_COPY, BOARD_TITLE, Phrase};
use crate::ui::settings_copy::{STEP_OFF, STEP_ON};
use crate::ui::{BoardPanel, BoardPhase, StartAnchor, StartKey, StartKeyEvent, StatusPanel};

/// The seconds the panel says, as it opens, what was not done before.
pub(super) const UNSAID_SHOWN: u8 = 8;

/// Where Start stands and over which window, for a panel that opens in its
/// place once it closed.
#[derive(Clone, Copy)]
pub(super) struct StartStand {
    return_to: Option<ForeignWindow>,
    /// The bar it opened from, when it did.
    bar: Option<WindowHandle>,
    /// The middle of its window.
    middle: PhysicalPoint,
}

impl AppState {
    /// Whether the clipboard history's panel holds the status window.
    pub(in crate::app::state) fn board_shown(&self) -> bool {
        self.status_flyout.visible && matches!(self.status_flyout.opened_for, Some((_, StatusKind::Hexboard)))
    }

    /// Whether it is open, and not already leaving with Esc still down.
    pub(in crate::app::state) fn board_open(&self) -> bool {
        self.board_shown() && !self.hexboard.board.escape_down
    }

    /// Note where Start stands before it closes for a run.
    pub(in crate::app::state) fn note_start_stand(&mut self) {
        self.hexboard.board.start = self.start_stand();
    }

    /// The run is done with where Start stood.
    pub(in crate::app::state) fn forget_start_stand(&mut self) {
        self.hexboard.board.start = None;
    }

    fn start_stand(&self) -> Option<StartStand> {
        self.start.visible.then(|| {
            let bounds = self.start.handle.screen_bounds();
            let middle = PhysicalPoint { x: (bounds.left + bounds.right) / 2, y: (bounds.top + bounds.bottom) / 2 };
            StartStand { return_to: self.front_at_press(), bar: self.start.opened_from, middle }
        })
    }

    /// Open the clipboard history, Hexway's own or Windows' panel as the
    /// settings say; Windows' too without Hexboard, or where Hexway has no
    /// folder to keep one in.
    pub(in crate::app::state) fn open_clipboard_history(&mut self) {
        let opens = self.settings_app.hexboard.board_settings().clipboard_history;
        if self.role.is_module() || !self.hexboard.answers_history(opens, hexboard_store_path().is_some()) {
            return self.open_panel(SystemPanel::ClipboardHistory);
        }
        self.open_board();
    }

    /// Hexboard's own shortcut: its panel whatever opens the clipboard
    /// history elsewhere, or its end while it is open.
    pub(in crate::app::state) fn toggle_board(&mut self) {
        if self.board_shown() {
            return self.close_status_flyout(true);
        }
        if !self.role.is_module() && self.hexboard.is_added() && hexboard_store_path().is_some() {
            self.open_board();
        }
    }

    /// Register Hexboard's shortcut anew when its file has another.
    pub(super) fn follow_board_hotkey(&mut self) {
        let wanted = self.settings_app.hexboard.board_settings().hotkey;
        if self.hexboard.hotkey.replace(wanted).unwrap_or(HotkeySetting::Off) != wanted {
            self.sync_hive_hotkeys();
        }
    }

    fn open_board(&mut self) {
        if self.render_device_lost || self.hexboard.quitting {
            return;
        }
        let start = self.hexboard.board.start.take().or_else(|| self.start_stand());
        let return_to = start.map_or_else(|| self.front_at_press(), |start| start.return_to);
        // One of Hexway's own windows takes no paste.
        self.remember_paste_target(return_to.filter(|window| window.process_id() != std::process::id()));
        let (handle, anchor) = self.board_stand(start);
        self.open_hexboard_store();

        let style = self.settings.effective.look.start_style;
        let filter = self.board_filter();
        let mut panel = BoardPanel::new(BoardPhase::Waiting, filter, board_clock(), self.catalog(), style);
        panel.set_double_click(double_click_time());
        self.hide_as_set(&mut panel, true);
        self.hexboard.board.renew();
        self.fill_board(&mut panel);
        panel.set_notes(self.board_notes());
        if let Some(line) = self.hexboard.board.unsaid.take() {
            panel.say(self.catalog().text(line).to_owned(), UNSAID_SHOWN);
        }
        self.show_status_panel((handle, StatusKind::Hexboard), StatusPanel::Hexboard(Box::new(panel)), anchor, return_to, false);
        self.refresh_board(false);
    }

    /// Where Start stands, or would: its bar's window, or with no bar the
    /// panel's own, and the screen that is centred on.
    fn board_stand(&mut self, start: Option<StartStand>) -> (WindowHandle, StartAnchor) {
        let source = match start {
            Some(StartStand { bar: Some(window), .. }) => {
                let bar = self.bars.iter().find(|bar| bar.handle == window && bar.spec.lineup.contains(BarModule::StartButton));
                bar.and_then(|bar| bar.bar.start_button_anchor()).map(|anchor| StartSource::Bar { window, anchor })
            }
            Some(_) => None,
            None => self.hotkey_source(),
        };
        if let Some(StartSource::Bar { window, anchor }) = source {
            self.hexboard.board.screen = None;
            return (window, anchor);
        }
        let screens = self.settings.screens.iter().map(|screen| &screen.monitor);
        let under_start = start.and_then(|start| screen_under(screens, start.middle).cloned());
        self.hexboard.board.screen = under_start.or_else(|| self.hotkey_monitor());
        let nowhere = LogicalRect { left: 0.0, top: 0.0, right: 0.0, bottom: 0.0 };
        (self.status_flyout.handle, StartAnchor { rect: nowhere, seam_center: None })
    }

    /// A key reached the panel. Esc closes it as it goes down, and the window
    /// behind gets the focus once it is up, so a held Esc repeats into nothing.
    pub(in crate::app::state) fn on_board_key(&mut self, event: KeyEvent) {
        if matches!(event, KeyEvent::Pressed { key: Key::Letter('P'), modifiers, repeat } if !repeat && modifiers.control && !modifiers.alt && !modifiers.shift) {
            return self.pin_on_board();
        }
        // A choice turns once for each press of the space bar.
        if event == KeyEvent::Character(' ') && typed_key_is_held() && self.open_board_panel().is_some_and(|panel| panel.is_asking() || panel.is_on_win_v()) {
            return;
        }
        let Some(event) = start_key_event(event) else {
            return;
        };
        if self.hexboard.board.escape_down {
            if event == StartKeyEvent::Released(StartKey::Escape) {
                self.close_status_flyout(true);
            }
            return;
        }
        let Some(StatusPanel::Hexboard(panel)) = self.status_flyout.panel.as_mut() else {
            return;
        };
        let outcome = panel.on_board_key(event);
        if outcome.dismiss {
            self.hexboard.board.escape_down = true;
            return self.leave_keeping_focus();
        }
        self.act_on_panel_outcome(outcome);
        self.refresh_board(false);
    }

    /// Ctrl+P, which no other field answers.
    fn pin_on_board(&mut self) {
        if !self.board_open() {
            return;
        }
        if let Some(outcome) = self.open_board_panel().map(BoardPanel::pin_chosen) {
            self.act_on_panel_outcome(outcome);
            self.refresh_board(false);
        }
    }

    /// Close the panel at once where it waits for Esc to come up: another
    /// takes its window.
    pub(in crate::app::state) fn end_board_leave(&mut self) {
        if self.hexboard.board.escape_down {
            self.close_status_flyout(false);
        }
    }

    /// Paste the item the panel names. The window remembered gets the focus
    /// while the panel still holds it to give.
    pub(in crate::app::state) fn paste_from_board(&mut self, id: u64, plain: bool) {
        let given = self.hexboard.paste_target.is_some();
        self.paste_history_item(id, plain);
        self.close_status_flyout(!given);
    }

    /// The person agreed: what is copied is kept from now on, in a copy that is
    /// no install until it closes. `win_v` is their choice about Win+V, where
    /// it was offered.
    pub(in crate::app::state) fn start_keeping(&mut self, win_v: Option<bool>) {
        self.answer_keeping(true, win_v);
        self.hexboard.board.first_copy_due = self.hexboard.records(&self.settings_app.hexboard.board_settings());
        self.refresh_board(true);
    }

    /// The person wants nothing kept, in a copy that is no install until it
    /// closes: what is kept already stays.
    pub(in crate::app::state) fn stop_keeping(&mut self) {
        self.answer_keeping(false, None);
        self.hexboard.board.first_copy_due = false;
        self.refresh_board(true);
    }

    fn answer_keeping(&mut self, yes: bool, win_v: Option<bool>) {
        let mut said = self.hexboard.answer(yes);
        if !said.is_empty() {
            said.extend(self.with_win_v(win_v));
            let label = Phrase::new(if yes { STEP_ON } else { STEP_OFF }).with_copy("setting", BOARD_TITLE);
            self.commit_hexpick_change(label, said, None);
            self.settle_new_answer();
        }
        // The file may have said so already: then its write changed nothing.
        self.sync_hexboard();
        self.refresh_settings_window();
    }

    /// "Not now" in the panel's ask: the list shows. With nothing to list the
    /// panel closes, unless the ask was opened from the list.
    pub(super) fn decline_keeping(&mut self) {
        let closes = !self.hexboard.board.asking && self.hexboard.keeps_nothing();
        // Closed first, so an answer that is not saved is not said in there.
        if closes {
            self.close_status_flyout(true);
        }
        self.stop_keeping();
    }

    /// Say once, at the first copy kept after the person agreed, that Hexway
    /// keeps them.
    pub(super) fn say_first_copy(&mut self) {
        let kept = self.hexboard.model.as_ref().is_some_and(|model| !model.listed.items().is_empty());
        if kept && std::mem::take(&mut self.hexboard.board.first_copy_due) {
            self.runs.runner.note_line(Phrase::new(BOARD_FIRST_COPY), None, LINE_SHOWN, Instant::now());
            self.after_runner_input(Vec::new());
        }
    }

    /// Close the panel, the focus going back when `give_focus_back`.
    pub(in crate::app::state) fn close_board(&mut self, give_focus_back: bool) {
        if self.board_shown() {
            self.close_status_flyout(give_focus_back);
        }
    }

    /// Whether `point`, in the status window's DIPs, is over the search field.
    pub(in crate::app::state) fn board_takes_text_at(&self, point: LogicalPoint) -> bool {
        matches!(&self.status_flyout.panel, Some(StatusPanel::Hexboard(panel)) if self.status_flyout.visible && panel.takes_text_at(point))
    }
}
