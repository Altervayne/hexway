//! Arranging Start: edit mode (a state, not an animation: nothing wiggles),
//! the name field a rename types into, the footer line a structural change is
//! announced in with its Undo, the "Saved" note, and the layout the
//! application hands back after each edit. Every edit leaves Start as one
//! `LayoutEdit`; the application commits it as one undoable step and hands
//! the new layout back, and Start lands where the edit says (its page, the
//! item it moved, a group or a label it made, its name field open on it).

// Submodules.
mod app_menus;
mod deadlines;
mod edit_keys;
mod group_menus;
mod layout_notice;
mod menu_keys;
mod menus;
mod naming;
mod panel_menus;
mod targets;
mod text_menu;
mod tile_menus;

// -- Std Imports --
use std::time::{Duration, Instant};

// -- Crate Imports --
use super::all_apps::AllApps;
use super::drag::{DragSession, Press};
use super::folder_panel::OpenFolder;
use crate::ui::controls::TextEdit;
use super::{Start, StartAction, StartOutcome, Target};
use crate::config::{ItemAddress, LayoutEdit, PageAddress, StartItem, StartLayout, TabAddress};
use crate::render::LogicalRect;

pub use layout_notice::layout_notice_words;
pub(super) use menus::{ContextMenu, MenuAction, MenuRow};

/// How long the footer line stays.
const FOOTER_LINE: Duration = Duration::from_secs(5);
/// How long "Saved" shows after a write lands.
const SAVED_NOTE: Duration = Duration::from_secs(1);

// #########
// # State #
// #########

/// What a rename names.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) enum NameSubject {
    Item(ItemAddress),
    Page(PageAddress),
    /// A tab of a panel on the current page.
    Tab(TabAddress),
    /// The name Start shows for the person; the keyboard opened its field.
    Account { by_keyboard: bool },
}

/// A name being typed: Enter keeps it, Esc puts the old one back.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct NameField {
    pub(super) subject: NameSubject,
    pub(super) text: TextEdit,
    pub(super) original: String,
}

/// A line in the footer, announcing a change, with its Undo, or with Redo
/// when it announces an undo; or saying what nothing can undo, with neither.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct FooterLine {
    pub(super) text: String,
    pub(super) until: Instant,
    pub(super) offers_redo: bool,
    /// It offers a step of the history, Undo or Redo.
    pub(super) offers_step: bool,
}

/// A tile flying home after a cancelled drag.
#[derive(Clone, Debug, PartialEq)]
pub(super) struct Flight {
    pub(super) item: StartItem,
    pub(super) from: LogicalRect,
    pub(super) to: LogicalRect,
    pub(super) until: Instant,
    pub(super) generation: u64,
}

/// Everything Start keeps for arranging.
#[derive(Debug, Default)]
pub(super) struct Arrange {
    pub(super) editing: bool,
    /// Tiles picked with Ctrl+click or Ctrl+Space, by index on the page.
    pub(super) selection: Vec<usize>,
    pub(super) name: Option<NameField>,
    pub(super) footer: Option<FooterLine>,
    pub(super) saved_until: Option<Instant>,
    pub(super) save_failed: bool,
    pub(super) can_undo: bool,
    pub(super) can_redo: bool,
    pub(super) menu: Option<ContextMenu>,
    /// The menus fitted to their words at the last frame.
    pub(super) menu_fit: super::draw::MenuFit,
    pub(super) press: Option<Press>,
    pub(super) drag: Option<DragSession>,
    /// A tab moving along its strip.
    pub(super) tab_drag: Option<super::tab_panel::TabDrag>,
    pub(super) flight: Option<Flight>,
    pub(super) folder: Option<OpenFolder>,
    pub(super) all_apps: Option<AllApps>,
    /// Lock Start layout: drags outside edit mode do nothing.
    pub(super) layout_locked: bool,
    /// `config.ini` sets the lock, so the app cannot change it.
    pub(super) lock_set_in_config: bool,
    /// What reading the layout last moved, as the footer last said it.
    pub(super) notice: crate::config::LayoutNotice,
    /// The width each item had before its menu's Full width, by record.
    pub(super) before_full_width: Vec<(String, u32)>,
}

impl Arrange {
    /// Every open starts in use mode, on the tiles, with nothing pending; the
    /// history, the save state and the widths Full width replaced stay.
    pub(super) fn reset_for_open(&mut self) {
        let (can_undo, can_redo, save_failed) = (self.can_undo, self.can_redo, self.save_failed);
        let (layout_locked, lock_set_in_config) = (self.layout_locked, self.lock_set_in_config);
        *self = Arrange {
            can_undo,
            can_redo,
            save_failed,
            layout_locked,
            lock_set_in_config,
            notice: self.notice,
            before_full_width: std::mem::take(&mut self.before_full_width),
            ..Arrange::default()
        };
    }

    pub(super) fn drag_added_page(&self) -> bool {
        self.drag.as_ref().is_some_and(|drag| drag.added_page)
    }
}

/// Where Start lands after an edit the application committed.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Landing {
    pub page: Option<usize>,
    pub focus: Option<ItemAddress>,
    /// A group or a label the edit made: its name field opens on it, its
    /// name all selected.
    pub to_name: Option<ItemAddress>,
    /// A tab the edit made: it shows, its name field open.
    pub to_name_tab: Option<TabAddress>,
    pub announcement: Option<String>,
    /// The announcement says an undo: its chip offers Redo.
    pub offers_redo: bool,
    /// The announcement says why nothing changed: it offers no Undo.
    pub refusal: bool,
}

// ###########################
// # From the application #
// ###########################

impl Start {
    /// The layout after an edit or a change on disk, and where to land; moved
    /// tiles slide to their places, and a press on a kept item's handle holds.
    pub fn set_layout(&mut self, layout: StartLayout, landing: Landing, now: Instant) {
        if self.arrange.drag.is_some() {
            self.cancel_drag(now);
        }
        let held = self.arrange.press.take();
        self.arrange.tab_drag = None;
        let old_page = self.layout.pages.get(self.page).cloned();
        self.take_layout(layout, now);
        self.arrange.press = held.filter(|press| self.handle_press_holds(press, old_page.as_ref()));
        let page = landing.page.unwrap_or(self.page);
        let page = page.min(self.layout.pages.len().saturating_sub(1));
        if page != self.page {
            let forward = page > self.page;
            self.page = page;
            self.motion.page_flipped(forward);
        } else if let Some(old_page) = old_page {
            self.start_reflow(&old_page, now);
        }
        self.motion.page_changed_in_place();
        self.arrange.selection.clear();
        self.arrange.menu = None;
        let folder_gone =
            self.arrange.folder.is_some() && !matches!(self.open_folder_item(), Some(StartItem::Folder { .. }));
        if folder_gone {
            self.arrange.folder = None;
        }
        if let Some(focus) = landing.focus.filter(|focus| focus.page == self.page) {
            self.focus = Some(match (focus.folder_index, focus.tab) {
                (Some(inner), _) if self.arrange.folder.is_some() => Target::FolderItem(inner),
                (_, Some(spot)) if self.shown_tab(focus.index) == Some(spot.tab) => Target::Inner(focus.index, spot.index),
                _ => Target::Tile(focus.index),
            });
        }
        if let Some(made) = landing.to_name.filter(|made| made.page == self.page) {
            self.arrange.folder = None;
            let written = self.address_of(made.index, None).unwrap_or(made);
            self.begin_rename(NameSubject::Item(written));
        }
        self.land_on_tab(landing.to_name_tab);
        if let Some(text) = landing.announcement.filter(|_| !self.picking_for_account()) {
            self.announce(text, now);
            if let Some(footer) = self.arrange.footer.as_mut() {
                footer.offers_redo = landing.offers_redo;
                footer.offers_step = !landing.refusal;
            }
        }
        if self.in_results() {
            self.refilter();
        }
    }

    /// Say `text` in the footer, with Undo, for five seconds.
    pub fn announce(&mut self, text: String, now: Instant) {
        self.arrange.footer = Some(FooterLine {
            text,
            until: now + FOOTER_LINE,
            offers_redo: false,
            offers_step: true,
        });
    }


    /// Whether there is a step to undo and one to redo.
    pub fn set_history(&mut self, can_undo: bool, can_redo: bool) -> bool {
        let changed = (can_undo, can_redo) != (self.arrange.can_undo, self.arrange.can_redo);
        self.arrange.can_undo = can_undo;
        self.arrange.can_redo = can_redo;
        changed
    }

    /// A write of Start's edits landed, or failed.
    pub fn note_saved(&mut self, saved: bool, now: Instant) {
        self.arrange.save_failed = !saved;
        self.arrange.saved_until = saved.then_some(now + SAVED_NOTE);
    }

    /// Start is hiding: a drag ends where it is (a tab its hold showed shows
    /// back), menus close, a name being typed is kept, and edit mode ends.
    /// Returns what that asks for.
    pub fn on_hide(&mut self) -> Vec<StartAction> {
        self.arrange.press = None;
        if let Some((panel, tab)) = self.arrange.drag.take().and_then(|drag| drag.switched_from) {
            self.show_tab_again(&panel, tab);
        }
        self.arrange.tab_drag = None;
        self.arrange.flight = None;
        self.arrange.menu = None;
        let mut actions: Vec<StartAction> = self.commit_name().into_iter().collect();
        actions.extend(self.end_editing().map(StartAction::Edit));
        actions
    }

    /// The edit that leaving edit mode makes, if any: the empty pages go.
    pub fn end_editing(&mut self) -> Option<LayoutEdit> {
        if !self.arrange.editing {
            return None;
        }
        self.arrange.editing = false;
        self.arrange.selection.clear();
        self.focus_off_label();
        let empty = self
            .layout
            .pages
            .iter()
            .any(|page| page.items.is_empty() && page.name.is_none());
        (empty && self.layout.pages.len() > 1).then_some(LayoutEdit::DropEmptyPages { keep: None })
    }

    /// Enter edit mode.
    pub fn enter_edit_mode(&mut self) -> StartOutcome {
        if self.arrange.editing {
            return StartOutcome::unchanged();
        }
        self.arrange.editing = true;
        self.arrange.all_apps = None;
        self.arrange.menu = None;
        self.motion.page_changed_in_place();
        StartOutcome::redraw(true)
    }

    /// Leave edit mode, keeping a name being typed; empty pages go.
    pub(super) fn leave_edit_mode(&mut self) -> StartOutcome {
        let committed = self.commit_name();
        self.motion.page_changed_in_place();
        if let Some(action) = committed {
            self.arrange.editing = false;
            self.focus_off_label();
            return StartOutcome::action(action);
        }
        match self.end_editing() {
            Some(edit) => StartOutcome::action(StartAction::Edit(edit)),
            None => StartOutcome::redraw(true),
        }
    }
}
