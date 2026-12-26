//! The panel's menus: an item's, opened by a right click, Shift+F10 or the
//! menu key; the pause's; and the one of the head's last button. The arrows
//! move over what can be done, Enter does it as it comes up, and Esc or a
//! click elsewhere closes the menu and nothing else.

// -- Crate Imports --
use super::acts::{BoardAct, BoardPause, asking, can_open};
use super::confirms::AskWhat;
use super::layout::rect;
use super::lines::Line;
use super::pointer::takes_plain;
use super::words::app_words;
use super::BoardPanel;
use crate::hexboard::Kind;
use crate::render::{LogicalPoint, LogicalRect};
use crate::ui::start::{StartKey, StartKeyEvent};
use crate::ui::status::PanelOutcome;

const WIDTH: f32 = 270.0;
const PADDING: f32 = 4.0;
const ROW: f32 = 32.0;
/// The hairline between two groups, with the room around it.
const SEPARATOR: f32 = 9.0;
/// The least room between a menu and the panel's edge.
const EDGE: f32 = 8.0;
/// Where a menu of the head hangs.
const HEAD_MENU_TOP: f32 = 44.0;

/// One line of a menu.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Entry {
    Paste,
    Plain,
    Copy,
    Pin,
    Delete,
    Open,
    Folder,
    NeverKeep,
    PauseFor(BoardPause),
    Clear,
    Everything,
}

/// What a menu is about.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum MenuOf {
    Item(u64),
    Pause,
    More,
}

/// A line of a menu, and whether it can be done and starts a group.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct MenuLine {
    pub(super) entry: Entry,
    pub(super) enabled: bool,
    pub(super) separated: bool,
}

/// An open menu.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct BoardMenu {
    pub(super) of: MenuOf,
    /// Its top left corner, before it is kept inside the panel.
    at: LogicalPoint,
    pub(super) selected: Option<usize>,
    /// The line that was lit as Enter went down here.
    armed: Option<usize>,
}

impl BoardPanel {
    /// Open the menu `of` at `at`, its first line lit when `by_keys`.
    pub(super) fn open_menu(&mut self, of: MenuOf, at: LogicalPoint, by_keys: bool) -> PanelOutcome {
        self.armed = None;
        let mut menu = BoardMenu { of, at, selected: None, armed: None };
        if by_keys {
            menu.selected = self.menu_lines(of).iter().position(|line| line.enabled);
        }
        self.acts.menu = Some(menu);
        PanelOutcome::redraw(true)
    }

    /// Open the menu of a button of the head, or close it when it is open.
    pub(super) fn toggle_head_menu(&mut self, of: MenuOf) -> PanelOutcome {
        if self.acts.menu.take().is_some_and(|menu| menu.of == of) {
            return PanelOutcome::redraw(true);
        }
        let [pause, _, more] = self.layout().head_icons();
        let under = if of == MenuOf::Pause { pause } else { more };
        let at = LogicalPoint { x: under.right - WIDTH, y: HEAD_MENU_TOP };
        self.open_menu(of, at, false)
    }

    /// Where the menu of the row of `id` opens without the pointer.
    pub(super) fn beside_row(&self, id: u64) -> LogicalPoint {
        let layout = self.layout();
        let line = self.lines.iter().position(|line| *line == Line::Item(id));
        let row = line.and_then(|line| layout.line_rects(&self.lines, self.scroll).nth(line));
        let bottom = row.map_or(layout.body().top, |row| row.bottom);
        LogicalPoint { x: 40.0, y: bottom }
    }

    /// The lines of the menu `of`.
    pub(super) fn menu_lines(&self, of: MenuOf) -> Vec<MenuLine> {
        let line = |entry| MenuLine { entry, enabled: true, separated: false };
        let id = match of {
            MenuOf::Pause => {
                let pauses = [BoardPause::HalfHour, BoardPause::Hour, BoardPause::UntilResumed];
                return pauses.map(|pause| line(Entry::PauseFor(pause))).to_vec();
            }
            MenuOf::More => return [Entry::Clear, Entry::Everything].map(line).to_vec(),
            MenuOf::Item(id) => id,
        };
        let Some(item) = self.listed.get(id) else {
            return Vec::new();
        };
        let there = !self.missing.contains(&id);
        let apart = |entry| MenuLine { separated: true, ..line(entry) };
        let plain = MenuLine { enabled: takes_plain(item.kind) || item.kind == Kind::Link, ..line(Entry::Plain) };
        let mut lines = vec![line(Entry::Paste), plain, line(Entry::Copy), apart(Entry::Pin), line(Entry::Delete)];
        if can_open(item) {
            lines.push(MenuLine { enabled: there, ..apart(Entry::Open) });
        }
        if item.kind == Kind::Files {
            lines.push(MenuLine { enabled: there, separated: !can_open(item), ..line(Entry::Folder) });
        }
        if app_words(item).is_some() {
            lines.push(apart(Entry::NeverKeep));
        }
        lines
    }

    /// The plate of the open menu and a box for each of its lines.
    pub(super) fn menu_layout(&self, menu: &BoardMenu, lines: &[MenuLine]) -> (LogicalRect, Vec<LogicalRect>) {
        let height = PADDING * 2.0 + lines.iter().map(|line| if line.separated { ROW + SEPARATOR } else { ROW }).sum::<f32>();
        let left = menu.at.x.min(self.size.width - WIDTH - EDGE).max(EDGE);
        let top = menu.at.y.min(self.size.height - height - EDGE).max(EDGE);
        let mut next = top + PADDING;
        let boxes = lines.iter().map(|line| {
            let place = rect(left + PADDING, if line.separated { next + SEPARATOR } else { next }, WIDTH - PADDING * 2.0, ROW);
            next = place.bottom;
            place
        });
        let boxes = boxes.collect();
        (rect(left, top, WIDTH, height), boxes)
    }

    /// Take one key while a menu is open. No letter reaches the search.
    pub(super) fn menu_key(&mut self, event: StartKeyEvent) -> PanelOutcome {
        let Some(mut menu) = self.acts.menu else {
            return PanelOutcome::redraw(false);
        };
        let lines = self.menu_lines(menu.of);
        let step = |by: usize| {
            let from = menu.selected.unwrap_or(if by == 1 { lines.len() - 1 } else { 0 });
            (1..=lines.len()).map(|step| (from + by * step) % lines.len()).find(|index| lines[*index].enabled)
        };
        match event {
            StartKeyEvent::Pressed { key: StartKey::Escape, .. } => {
                self.acts.menu = None;
                return PanelOutcome::redraw(true);
            }
            StartKeyEvent::Pressed { key: StartKey::Enter, repeat: false, .. } => menu.armed = menu.selected,
            StartKeyEvent::Released(StartKey::Enter) => {
                if let Some(line) = menu.armed.take().and_then(|index| lines.get(index)).filter(|line| line.enabled) {
                    return self.do_entry(line.entry, false);
                }
            }
            StartKeyEvent::Pressed { key: StartKey::Down, .. } if !lines.is_empty() => menu.selected = step(1),
            StartKeyEvent::Pressed { key: StartKey::Up, .. } if !lines.is_empty() => menu.selected = step(lines.len() - 1),
            _ => return PanelOutcome::redraw(false),
        }
        self.acts.menu = Some(menu);
        PanelOutcome::redraw(true)
    }

    /// Do the line at `index` of the open menu, clicked.
    pub(super) fn do_line(&mut self, index: usize) -> PanelOutcome {
        let lines = self.acts.menu.map(|menu| self.menu_lines(menu.of)).unwrap_or_default();
        match lines.get(index).filter(|line| line.enabled) {
            Some(line) => self.do_entry(line.entry, true),
            None => PanelOutcome::redraw(false),
        }
    }

    /// Do `entry` for the item of the menu, which closes.
    fn do_entry(&mut self, entry: Entry, clicked: bool) -> PanelOutcome {
        let Some(menu) = self.acts.menu.take() else {
            return PanelOutcome::redraw(false);
        };
        let on = match menu.of {
            MenuOf::Item(id) if self.item(Some(id)).is_none() => return PanelOutcome::redraw(true),
            MenuOf::Item(id) => {
                self.select(Some(id));
                Some(id)
            }
            MenuOf::Pause | MenuOf::More => None,
        };
        let pointer = clicked.then_some(self.acts.double_click);
        match entry {
            Entry::Paste => self.pick(on, false),
            Entry::Plain => self.pick(on, true),
            Entry::Copy => self.copy_item(on),
            Entry::Pin => self.pin_item(on),
            Entry::Delete => self.delete_item(on),
            Entry::Open => self.open_item(on, false),
            Entry::Folder => self.open_item(on, true),
            Entry::NeverKeep => match self.item(on).and_then(|item| Some((item.source.clone()?, app_words(item)?))) {
                Some((program, app)) => self.ask(AskWhat::NeverKeep { program, app }, pointer),
                None => PanelOutcome::redraw(true),
            },
            Entry::PauseFor(pause) => asking(BoardAct::Pause(pause)),
            Entry::Clear => self.ask(AskWhat::Clear, pointer),
            Entry::Everything => self.ask(AskWhat::Everything, pointer),
        }
    }
}
