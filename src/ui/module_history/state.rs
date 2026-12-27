//! What the history window holds between frames: the list as the model
//! shows it under the filter, the search and the sort chosen, laid out in
//! lines. A choice that changes which rows show (a filter, a sort, a search)
//! starts the list at the top, and counts as a new generation of the view,
//! which is when the thumbnails' epoch turns. How far the list is scrolled,
//! the row the keys act on, the pictures the application gave each row and
//! the row that says "Copied" are in `state_rows`; the cursor in a grid is in
//! `state_grid`, the selection, the detail sheet, the menu and the view are
//! in `state_picks`, and an inline confirm in `confirm`.

// -- Std Imports --
use std::cell::{Cell, RefCell};
use std::collections::HashMap;
use std::time::Instant;

// -- Crate Imports --
use super::grid::HistoryView;
use super::confirm::Confirm;
use super::layout::{MODULES_HISTORY_SIZE, Placed, main_width};
use super::model::{HistoryFilter, HistoryModel, HistorySort, Section, WindowItem};
use super::state_picks::Picks;
use super::toast::HistoryToast;
use crate::calendar::CivilDate;
use crate::config::{CopyFormat, HexColour, ModuleSet};
use crate::ui::RowThumb;
use crate::ui::controls::{FieldLayout, TextEdit};
use crate::ui::status::middle_trimmed;

/// How many cut titles are kept before they are let go.
const TITLES_KEPT: usize = 400;

/// What the application hands the window: every entry, newest first, with
/// the local day it is, the capture key the empty list names, and the count
/// the history was cut at, when it was. Until the history was read once
/// (`read` false) an empty list says nothing, rather than that nothing was
/// captured.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct HistoryWindowFeed {
    pub items: Vec<WindowItem>,
    pub today: CivilDate,
    pub capture_key: Option<String>,
    pub cut: Option<usize>,
    pub read: bool,
    /// The format a colour is copied in, the one setting the colour history
    /// window and the Colours view share.
    pub format: CopyFormat,
    /// The modules not added, whose filters the rail leaves out.
    pub not_added: ModuleSet,
}

/// Why the list shows no row.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(in crate::ui) enum Empty {
    /// The history holds nothing.
    Nothing,
    /// A search found nothing.
    NoMatch,
    /// A filter holds nothing.
    Filter(HistoryFilter),
}

/// The window's state.
pub(in crate::ui) struct HistoryWindowState {
    pub(super) model: HistoryModel,
    capture_key: Option<String>,
    cut: Option<usize>,
    read: bool,
    pub(super) format: CopyFormat,
    pub(in crate::ui) not_added: ModuleSet,
    pub(in crate::ui) filter: HistoryFilter,
    pub(in crate::ui) sort: HistorySort,
    /// How Screenshots and Recordings are laid out, and the width of the
    /// main area their columns follow.
    pub(super) view: HistoryView,
    pub(super) width: f32,
    /// The selection, the sheet and the menu.
    pub(super) picks: Picks,
    /// The confirm open on a delete or a clear, and what the foot says.
    pub(super) confirm: Option<Confirm>,
    pub(super) toast: HistoryToast,
    /// The Space key down is the keyboard's repeat: its character acts on
    /// nothing.
    pub(in crate::ui) space_repeat: bool,
    /// The picture the sheet's preview draws, with the entry it is of.
    pub(super) preview: Option<(u64, RowThumb)>,
    pub(in crate::ui) search: TextEdit,
    /// Where the search's text fell at the last frame, for the pointer.
    pub(in crate::ui) search_layout: Option<FieldLayout>,
    /// The places of the entries shown, the sections they make and the
    /// lines those lay out as.
    pub(super) shown: Vec<usize>,
    pub(super) sections: Vec<Section>,
    pub(super) placed: Vec<Placed>,
    pub(super) content: f32,
    pub(super) scroll: f32,
    /// The viewport the list was last read in, which a reflow clamps to.
    pub(super) viewport: Cell<f32>,
    /// The key of the row the keys act on.
    pub(super) cursor: Option<u64>,
    /// The newest colour the history holds, which the Colours view shows
    /// until another is chosen.
    pub(super) newest: Option<HexColour>,
    pub(super) thumbs: Vec<(u64, RowThumb)>,
    /// The row that says how its copy went, since when, and whether it failed.
    pub(super) copied: Option<(u64, Instant, bool)>,
    generation: u64,
    /// A choice changed the rows shown and nobody has taken note yet.
    view_changed: bool,
    /// The keys of the rows the last frame drew.
    pub(super) on_screen: Vec<u64>,
    /// How far below its top the held scroll thumb was taken.
    pub(in crate::ui) thumb_grab: f32,
    /// Each title cut for the room it was drawn in, by row key and room, so a
    /// repaint measures no text; let go when the list changes.
    titles: RefCell<HashMap<(u64, u32), String>>,
}

impl HistoryWindowState {
    /// A window with nothing in it yet, on the newest first sort with no
    /// filter and no search.
    pub(in crate::ui) fn new() -> HistoryWindowState {
        let today = CivilDate { year: 1970, month: 1, day: 1 };
        HistoryWindowState {
            model: HistoryModel::new(Vec::new(), today),
            capture_key: None,
            cut: None,
            read: false,
            format: CopyFormat::Hex,
            not_added: ModuleSet::NONE,
            filter: HistoryFilter::All,
            sort: HistorySort::Newest,
            view: HistoryView::default(),
            width: main_width(MODULES_HISTORY_SIZE.width),
            picks: Picks::default(),
            confirm: None,
            toast: HistoryToast::default(),
            space_repeat: false,
            preview: None,
            search: TextEdit::default(),
            search_layout: None,
            shown: Vec::new(),
            sections: Vec::new(),
            placed: Vec::new(),
            content: 0.0,
            scroll: 0.0,
            viewport: Cell::new(0.0),
            cursor: None,
            newest: None,
            thumbs: Vec::new(),
            copied: None,
            generation: 0,
            view_changed: false,
            on_screen: Vec::new(),
            thumb_grab: 0.0,
            titles: RefCell::default(),
        }
    }

    /// `text`, the title of the row under `key`, cut to fit `room` as
    /// `measure` says, kept for the next frame.
    pub(in crate::ui) fn trimmed_title(&self, key: u64, text: &str, room: f32, measure: &dyn Fn(&str) -> f32) -> String {
        let mut kept = self.titles.borrow_mut();
        if kept.len() > TITLES_KEPT {
            kept.clear();
        }
        kept.entry((key, room.to_bits())).or_insert_with(|| middle_trimmed(text, room, measure)).clone()
    }

    /// Take a new feed. Whether anything the window shows changed.
    pub(in crate::ui) fn set_feed(&mut self, feed: HistoryWindowFeed) -> bool {
        let model = HistoryModel::new(feed.items, feed.today);
        let same = feed.capture_key == self.capture_key && feed.cut == self.cut && feed.read == self.read;
        let same = same && feed.format == self.format && feed.not_added == self.not_added;
        if model == self.model && same {
            return false;
        }
        self.model = model;
        self.titles.borrow_mut().clear();
        self.capture_key = feed.capture_key;
        self.cut = feed.cut;
        self.read = feed.read;
        self.format = feed.format;
        self.not_added = feed.not_added;
        self.rebuild();
        true
    }

    /// Lay the list out again from the model and the choices.
    fn rebuild(&mut self) {
        self.lay_out();
        if self.cursor.is_some_and(|key| self.cursor_index_of(key).is_none()) {
            self.cursor = None;
        }
        self.prune_picks();
        self.settle_confirm();
    }

    /// The choice just made changed which rows show.
    pub(super) fn changed_view(&mut self) {
        // A confirm never outlives the view it was asked in, so it cannot come back armed.
        self.confirm = None;
        self.view_changed = true;
        self.rebuild();
        self.scroll = 0.0;
        self.cursor = None;
        self.generation += 1;
    }

    pub(in crate::ui) fn capture_key(&self) -> Option<&str> {
        self.capture_key.as_deref()
    }

    /// The count Hexsnap's history was cut at, while it was and the filter
    /// lists Hexsnap's entries (colours and measures are not cut by it).
    pub(in crate::ui) fn cut(&self) -> Option<usize> {
        let hexsnap = matches!(
            self.filter,
            HistoryFilter::All | HistoryFilter::Screenshots | HistoryFilter::Recordings | HistoryFilter::Text
        );
        self.cut.filter(|_| hexsnap)
    }

    /// How many entries each filter of the rail lets through.
    pub(in crate::ui) fn counts(&self) -> [usize; 7] {
        self.model.counts()
    }

    /// Choose `filter`. Whether it was another.
    pub(in crate::ui) fn select_filter(&mut self, filter: HistoryFilter) -> bool {
        if self.filter == filter {
            return false;
        }
        self.filter = filter;
        self.changed_view();
        true
    }

    /// Go to the next sort.
    pub(in crate::ui) fn cycle_sort(&mut self) {
        self.sort = self.sort.next();
        self.changed_view();
    }

    /// Edit the search with `apply`; a text that changed shows other rows.
    /// Whether anything about the field changed.
    pub(in crate::ui) fn edit_search(&mut self, apply: impl FnOnce(&mut TextEdit) -> bool) -> bool {
        let before = self.search.text().to_owned();
        let changed = apply(&mut self.search);
        // Spaces between or around the words search for the same rows.
        if !self.search.text().split_whitespace().eq(before.split_whitespace()) {
            self.changed_view();
        }
        changed
    }

    /// Empty the search. Whether there was text.
    pub(in crate::ui) fn clear_search(&mut self) -> bool {
        if self.search.is_empty() {
            return false;
        }
        self.search = TextEdit::default();
        self.changed_view();
        true
    }

    /// Whether the search holds a word to look for.
    pub(in crate::ui) fn searching(&self) -> bool {
        !self.search.text().trim().is_empty()
    }

    /// Why no row shows, when none does and the history was read.
    pub(in crate::ui) fn empty(&self) -> Option<Empty> {
        match (self.shown.is_empty() && self.read, self.searching(), self.filter) {
            (false, ..) => None,
            (true, true, _) => Some(Empty::NoMatch),
            (true, false, HistoryFilter::All) => Some(Empty::Nothing),
            (true, false, filter) => Some(Empty::Filter(filter)),
        }
    }

    /// Whether the rows shown changed by a choice since this was last asked.
    pub(in crate::ui) fn take_view_change(&mut self) -> bool {
        std::mem::take(&mut self.view_changed)
    }

    pub(in crate::ui) fn generation(&self) -> u64 {
        self.generation
    }

    /// Entry `place` of the model.
    pub(in crate::ui) fn item(&self, place: usize) -> Option<&WindowItem> {
        self.model.item(place)
    }

    pub(in crate::ui) fn section(&self, place: usize) -> Option<&Section> {
        self.sections.get(place)
    }
}
