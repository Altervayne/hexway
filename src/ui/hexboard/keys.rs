//! The panel's keyboard: letters go to the search and never act; the arrows,
//! PgUp and PgDn move over the items, Home and End too while nothing is
//! typed; Tab goes through the filters; Ctrl+Space shows one hidden item; Esc
//! clears the search, then closes. What acts on an item is in `acts`, and an
//! open menu or ask takes every key. In the welcome Tab and the arrows move
//! between its answers and Space turns its choice. Enter acts as it comes up, and only when
//! it went down here: the Enter that opened the panel from Start is let go,
//! and nothing is pasted with it still held.

// -- Std Imports --
use std::time::Instant;

// -- Crate Imports --
use super::lines::{FILTERS, Line, item_of};
use super::acts::{BoardAct, asking};
use super::win_v_line::WelcomeStop;
use super::{Armed, BoardPanel, BoardPhase};
use crate::config::PanelFilter;
use crate::hexboard::Kind;
use crate::ui::controls::TextEdit;
use crate::ui::start::{StartKey, StartKeyEvent, StartModifiers};
use crate::ui::status::{PanelAction, PanelOutcome};

/// How many items PgUp and PgDn pass.
const PAGE: isize = 8;

impl BoardPanel {
    /// Take one key.
    pub fn on_board_key(&mut self, event: StartKeyEvent) -> PanelOutcome {
        let spent = std::mem::take(&mut self.space_spent);
        if self.acts.ask.is_some() {
            return self.ask_key(event);
        }
        if self.acts.menu.is_some() {
            return self.menu_key(event);
        }
        match event {
            StartKeyEvent::Character(' ') if spent => PanelOutcome::redraw(false),
            StartKeyEvent::Character(' ') if self.is_on_win_v() => self.turn_win_v(),
            StartKeyEvent::Character(character) => self.type_character(character),
            StartKeyEvent::Pressed { key: StartKey::Enter, modifiers, repeat } => {
                if !repeat && !modifiers.control && !modifiers.alt {
                    self.armed = Some(Armed { plain: modifiers.shift, item: self.selected, at: Instant::now() });
                }
                PanelOutcome::redraw(false)
            }
            StartKeyEvent::Released(StartKey::Enter) => match self.armed.take() {
                Some(armed) => self.enter(armed),
                None => PanelOutcome::redraw(false),
            },
            StartKeyEvent::Pressed { key: StartKey::Escape, repeat, .. } => self.escape(repeat),
            StartKeyEvent::Pressed { key, modifiers, repeat } if self.phase != BoardPhase::Welcome => {
                self.act_key(key, modifiers, repeat).unwrap_or_else(|| self.command(key, modifiers))
            }
            StartKeyEvent::Pressed { key: key @ (StartKey::Tab | StartKey::Left | StartKey::Right), modifiers, .. } => {
                self.step_welcome(key == StartKey::Left || (key == StartKey::Tab && modifiers.shift));
                PanelOutcome::redraw(true)
            }
            StartKeyEvent::Pressed { .. } | StartKeyEvent::Released(_) => PanelOutcome::redraw(false),
        }
    }

    fn enter(&mut self, armed: Armed) -> PanelOutcome {
        match self.phase {
            BoardPhase::Welcome if armed.plain => PanelOutcome::redraw(false),
            BoardPhase::Welcome if self.acts.welcome_at == WelcomeStop::NotNow => asking(BoardAct::NotNow),
            BoardPhase::Welcome => self.agree(Some(armed.at)),
            BoardPhase::Waiting => {
                self.waiting = Some(armed.plain);
                PanelOutcome::redraw(false)
            }
            BoardPhase::List => self.pick(armed.item, armed.plain),
        }
    }

    /// Paste the item `id`, or its text alone when `plain`, which only a text
    /// has.
    pub(super) fn pick(&mut self, id: Option<u64>, plain: bool) -> PanelOutcome {
        let Some(item) = self.item(id) else {
            return PanelOutcome::redraw(true);
        };
        let (id, kind) = (item.id, item.kind);
        if plain && matches!(kind, Kind::Image | Kind::Files) {
            return PanelOutcome::redraw(true);
        }
        if self.missing.contains(&id) {
            self.say_gone();
            return PanelOutcome::redraw(true);
        }
        PanelOutcome::asking(PanelAction::PasteHistoryItem { id, plain })
    }

    fn escape(&mut self, repeat: bool) -> PanelOutcome {
        if self.phase != BoardPhase::Welcome && !self.query.is_empty() {
            self.query = TextEdit::default();
            self.relist(true);
            return PanelOutcome::redraw(true);
        }
        // Held, it clears the search and stops there.
        if repeat { PanelOutcome::redraw(false) } else { PanelOutcome::closing(None) }
    }

    fn type_character(&mut self, character: char) -> PanelOutcome {
        if self.phase == BoardPhase::Welcome || !self.query.insert(&character.to_string()) {
            return PanelOutcome::redraw(false);
        }
        self.relist(true);
        PanelOutcome::redraw(true)
    }

    fn command(&mut self, key: StartKey, modifiers: StartModifiers) -> PanelOutcome {
        let bare = self.query.is_empty();
        PanelOutcome::redraw(match key {
            StartKey::Up => self.step(-1),
            StartKey::Down => self.step(1),
            StartKey::PageUp => self.step(-PAGE),
            StartKey::PageDown => self.step(PAGE),
            StartKey::Home if bare => self.step(isize::MIN),
            StartKey::End if bare => self.step(isize::MAX),
            StartKey::Tab => self.cycle_filter(modifiers.shift),
            StartKey::Select => {
                self.space_spent = true;
                self.reveal()
            }
            _ => return self.field_key(key, modifiers),
        })
    }

    /// Move the selection `by` items, stopping at both ends.
    fn step(&mut self, by: isize) -> bool {
        let items: Vec<usize> = (0..self.lines.len()).filter(|line| item_of(&self.lines[*line]).is_some()).collect();
        let Some(last) = items.len().checked_sub(1) else {
            return false;
        };
        let chosen = self.selected.map(Line::Item);
        let at = items.iter().position(|line| Some(self.lines[*line]) == chosen).unwrap_or(0);
        self.select_line(items[at.saturating_add_signed(by).min(last)])
    }

    fn cycle_filter(&mut self, back: bool) -> bool {
        let at = FILTERS.iter().position(|(filter, _)| *filter == self.filter).unwrap_or(0);
        let next = if back { at + FILTERS.len() - 1 } else { at + 1 } % FILTERS.len();
        self.choose_filter(FILTERS[next].0)
    }

    pub(super) fn choose_filter(&mut self, filter: PanelFilter) -> bool {
        let changed = self.filter != filter;
        if changed {
            self.filter = filter;
            self.relist(true);
        }
        changed
    }

    /// Show the item chosen while the others stay hidden, or hide it again.
    fn reveal(&mut self) -> bool {
        if !self.hidden || self.selected.is_none() {
            return false;
        }
        if self.revealed == self.selected {
            self.cover();
        } else {
            self.revealed = self.selected;
            self.fitted.preview = None;
        }
        true
    }
}
