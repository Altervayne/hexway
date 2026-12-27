//! What can be done with the item chosen and with the whole history, as the
//! panel asks it of the application: each act, the keys that ask for one, and
//! what the search field copies or pastes. Nothing here erases by itself: a
//! delete waits for its Undo, and a clear for its confirm (`confirms`). A key
//! held down repeats none of them.

// -- Std Imports --
use std::collections::BTreeMap;
use std::path::Path;
use std::time::{Duration, Instant};

// -- Crate Imports --
use super::win_v_line::{WelcomeStop, WinVLine};
use super::confirms::{Ask, AskWhat};
use super::item_menu::{BoardMenu, MenuOf};
use super::lines::{Line, item_of};
use super::{BoardPanel, BoardPhase};
use crate::config::runs_something;
use crate::hexboard::{Item, Kind, is_link};
use crate::render::LogicalPoint;
use crate::ui::controls::{ClipboardWish, pasted_line, text_command};
use crate::ui::start::{Arming, StartKey, StartModifiers};
use crate::ui::status::{PanelAction, PanelOutcome};

/// The ticks the line of a refused pin stays.
const PIN_FULL_TICKS: u8 = 8;

/// How long the person pauses for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BoardPause {
    HalfHour,
    Hour,
    UntilResumed,
}

/// What the panel asks of the history.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BoardAct {
    /// Put the item on the clipboard, and close.
    Copy(u64),
    Pin { id: u64, on: bool },
    /// Delete the item, listed as copied `copies` times, once its Undo has
    /// left.
    Delete { id: u64, copies: u32 },
    /// Put back the item deleted last.
    Undo,
    /// Open what the item is, or show its file in its folder.
    Open { id: u64, folder: bool },
    /// Keep nothing more from the app `take_left_out` gives, and with
    /// `remove` nothing it gave either.
    NeverKeep { remove: bool },
    /// Clear the history, the pinned items only when `pinned`.
    Clear { pinned: bool },
    /// Clear everything, the key too.
    ClearEverything,
    Pause(BoardPause),
    Resume,
    /// Ask whether copies are kept, from the list of a history turned off.
    AskToKeep,
    /// The person was asked and wants nothing kept.
    NotNow,
    /// Hide the previews, or show them again.
    ToggleHidden,
    /// Whether the items past the limits go.
    AnswerHeld { remove: bool },
    /// The line about the store was read.
    Told,
    /// Copy what `take_copied` gives.
    CopyField,
    /// Give the search field what the clipboard holds.
    PasteField,
}

/// What is open over the list, and what waits for the application.
#[derive(Debug, Default)]
pub(super) struct Acts {
    pub(super) menu: Option<BoardMenu>,
    pub(super) ask: Option<Ask>,
    /// The deleted items the store still lists, with how often each had been
    /// copied: one copied again since shows again.
    pub(super) out: BTreeMap<u64, u32>,
    /// The share left of the time a delete can be undone.
    pub(super) undo: Option<f32>,
    /// The ticks left to the line of a refused pin.
    pub(super) pin_full: u8,
    pub(super) pressed_at: Option<Instant>,
    /// The item that was chosen as the pointer went down: its buttons act on
    /// that one, whatever the list became meanwhile.
    pub(super) pressed_on: Option<u64>,
    /// The item the pointer chose last, and where it was over it.
    pub(super) chosen_at: Option<(u64, LogicalPoint)>,
    /// When the pointer last moved over a row it did not choose, on its way to
    /// the buttons.
    pub(super) passing: Option<Instant>,
    /// The welcome that took a list's place says yes only once this armed.
    pub(super) welcome: Option<Arming>,
    /// What the keyboard is on in the welcome.
    pub(super) welcome_at: WelcomeStop,
    /// The welcome's choice about Win+V, where it is offered.
    pub(super) win_v: Option<WinVLine>,
    pub(super) double_click: Duration,
    copied: Option<String>,
    /// The program to keep nothing more from, and the app's name.
    pub(super) left_out: Option<(String, String)>,
}

pub(super) fn asking(act: BoardAct) -> PanelOutcome {
    PanelOutcome::asking(PanelAction::Board(act))
}

impl BoardPanel {
    /// Do what `key` asks of an item or of the history, or `None` when it is
    /// none of these keys.
    pub(super) fn act_key(&mut self, key: StartKey, modifiers: StartModifiers, repeat: bool) -> Option<PanelOutcome> {
        if self.phase != BoardPhase::List || modifiers.alt {
            return None;
        }
        let StartModifiers { control, shift, .. } = modifiers;
        let selection = self.query.selection().is_some();
        let once = |outcome: PanelOutcome| if repeat { PanelOutcome::redraw(false) } else { outcome };
        Some(match key {
            StartKey::Copy if !selection => match repeat {
                true => PanelOutcome::redraw(false),
                false => self.copy_item(self.selected),
            },
            StartKey::Undo if self.acts.undo.is_some() => once(asking(BoardAct::Undo)),
            StartKey::Delete if control && shift => match repeat {
                true => PanelOutcome::redraw(false),
                false => self.ask(AskWhat::Clear, None),
            },
            StartKey::Delete if !control && !shift && !selection && self.query.caret() == self.query.length() => match repeat {
                true => PanelOutcome::redraw(false),
                false => self.delete_item(self.selected),
            },
            StartKey::ContextMenu if !repeat => self.open_menu_at_chosen(),
            _ => return None,
        })
    }

    /// Do what `key` asks of the search field.
    pub(super) fn field_key(&mut self, key: StartKey, modifiers: StartModifiers) -> PanelOutcome {
        let Some(command) = text_command(key, modifiers) else {
            return PanelOutcome::redraw(false);
        };
        let applied = self.query.apply(command);
        if applied.text_changed {
            self.relist(true);
        }
        match applied.clipboard {
            ClipboardWish::None => PanelOutcome::redraw(applied.changed),
            ClipboardWish::Put(text) => {
                self.acts.copied = Some(text);
                asking(BoardAct::CopyField)
            }
            ClipboardWish::Fetch => asking(BoardAct::PasteField),
        }
    }

    /// What the search field copied or cut, for the clipboard.
    pub fn take_copied(&mut self) -> Option<String> {
        self.acts.copied.take()
    }

    /// The program to keep nothing more from, and the name of its app.
    pub fn take_left_out(&mut self) -> Option<(String, String)> {
        self.acts.left_out.take()
    }

    /// Paste `text` into the search field, its line breaks made spaces.
    pub fn paste_text(&mut self, text: &str) -> PanelOutcome {
        let usable = self.phase != BoardPhase::Welcome && self.acts.ask.is_none();
        let changed = usable && self.query.insert(&pasted_line(text));
        if changed {
            self.acts.menu = None;
            self.relist(true);
        }
        PanelOutcome::redraw(changed)
    }

    /// Pin the item chosen, or take its pin away, unless something is open
    /// over the list.
    pub fn pin_chosen(&mut self) -> PanelOutcome {
        self.pin_item(self.selected)
    }

    pub(super) fn pin_item(&mut self, id: Option<u64>) -> PanelOutcome {
        match self.item(id) {
            Some(item) if self.acts.ask.is_none() => {
                let act = BoardAct::Pin { id: item.id, on: !item.pinned };
                self.acts.menu = None;
                self.set_pin_full(0);
                asking(act)
            }
            _ => PanelOutcome::redraw(false),
        }
    }

    /// The item was not pinned: the pins are at their limit.
    pub fn refuse_pin(&mut self) {
        self.set_pin_full(PIN_FULL_TICKS);
    }

    fn set_pin_full(&mut self, ticks: u8) {
        self.acts.pin_full = ticks;
        self.lines_changed();
    }

    /// The item `id`, while it is listed and was not deleted here.
    pub(super) fn item(&self, id: Option<u64>) -> Option<&Item> {
        id.and_then(|id| self.listed.get(id)).filter(|item| !self.is_out(item))
    }

    pub(super) fn copy_item(&mut self, id: Option<u64>) -> PanelOutcome {
        let Some(id) = self.item(id).map(|item| item.id) else {
            return PanelOutcome::redraw(false);
        };
        if self.missing.contains(&id) {
            self.say_gone();
            return PanelOutcome::redraw(true);
        }
        asking(BoardAct::Copy(id))
    }

    /// Open the item `id`, or show it in its `folder`.
    pub(super) fn open_item(&mut self, id: Option<u64>, folder: bool) -> PanelOutcome {
        let Some(item) = self.item(id).filter(|item| if folder { item.kind == Kind::Files } else { can_open(item) }) else {
            return PanelOutcome::redraw(false);
        };
        let id = item.id;
        if self.missing.contains(&id) {
            self.say_gone();
            return PanelOutcome::redraw(true);
        }
        asking(BoardAct::Open { id, folder })
    }

    /// Take the item `id` off the list: it is deleted once its Undo has left.
    /// Where it was the one chosen, the one in its place is next.
    pub(super) fn delete_item(&mut self, id: Option<u64>) -> PanelOutcome {
        let Some((id, copies)) = self.item(id).map(|item| (item.id, item.copies)) else {
            return PanelOutcome::redraw(false);
        };
        let items = |lines: &[Line]| lines.iter().filter_map(item_of).collect::<Vec<u64>>();
        let chosen = self.selected == Some(id);
        let place = items(&self.lines).iter().position(|listed| *listed == id).unwrap_or(0);
        self.acts.out.insert(id, copies);
        self.relist(false);
        let left = items(&self.lines);
        if let Some(next) = left.get(place.min(left.len().saturating_sub(1))).filter(|_| chosen) {
            self.choose(*next);
        }
        asking(BoardAct::Delete { id, copies })
    }

    /// Undo put the item `id` back: it is chosen again.
    pub fn put_back(&mut self, id: u64) {
        self.acts.out.remove(&id);
        self.acts.undo = None;
        self.relist(false);
        self.choose(id);
    }

    fn choose(&mut self, id: u64) {
        if let Some(line) = self.lines.iter().position(|line| *line == Line::Item(id)) {
            self.select_line(line);
        }
    }

    /// Whether a confirm or the welcome is still arming, which is drawn as it
    /// goes.
    pub fn is_arming(&self) -> bool {
        self.acts.ask.as_ref().is_some_and(Ask::is_arming) || self.welcome_arming().is_some()
    }

    /// Whether something is asked, over everything else.
    pub fn is_asking(&self) -> bool {
        self.acts.ask.is_some()
    }

    fn open_menu_at_chosen(&mut self) -> PanelOutcome {
        let Some(id) = self.chosen().map(|item| item.id) else {
            return PanelOutcome::redraw(false);
        };
        let at = self.beside_row(id);
        self.open_menu(MenuOf::Item(id), at, true)
    }
}

/// Whether `item` opens: a link, or one file whose ending is of none that run
/// something.
pub(super) fn can_open(item: &Item) -> bool {
    match (item.kind, &item.names[..]) {
        (Kind::Link, _) => is_link(item.head.trim()),
        (Kind::Files, [name]) => !runs_something(Path::new(name)),
        _ => false,
    }
}
