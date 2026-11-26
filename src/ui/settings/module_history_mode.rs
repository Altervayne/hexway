//! The modules history window as a mode of the settings view: the same
//! frame, title bar, hover, press, focus and caret, with the history's rail,
//! strip and list in place of the rail and the page. Its title bar has no
//! maximize, no Back and no Keep on top: Minimize and Close, and the window
//! sizes from its edges. What a control asks of the application goes out as
//! an action by the row's key, since the files, the clipboard and the
//! favourites are the application's; what the window shows is handed in as a
//! feed and as the pictures of the rows on screen and of the sheet's preview.
//! Its keys and pointer are in `module_history_input` and
//! `module_history_pointer`, its stops in `module_history_focus`, its
//! selection, sheet and menu in `module_history_picks`, and its removals in
//! `module_history_removal`.

// -- Std Imports --
use std::time::Instant;

// -- Crate Imports --
use super::caption_mark::CaptionMark;
use super::geometry::{Regions, TITLE_HEIGHT};
use super::outcome::{SettingsAction, SettingsOutcome};
use super::target::Target;
use super::{Page, SettingsView};
use crate::config::BarStyle;
use crate::locale::Catalog;
use crate::render::theme::Palette;
use crate::render::{Error as RenderError, LogicalRect, LogicalSize, RenderContext};
use crate::ui::ModuleLogo;
use crate::ui::converter::{ConverterTip, ConverterTipOwner};
use crate::ui::copy::{HISTORY_REMOVE, HISTORY_VIEW_GRID, HISTORY_VIEW_LIST, MODULES_HISTORY_TITLE};
use crate::ui::module_history::{
    BARE_REMOVE_WIDTH, Drawn, HistoryAction, HistoryFilter, HistoryView, HistoryWindowFeed, HistoryWindowState,
    MODULES_HISTORY_SIZE, Scene, WindowTarget, draw_history_body,
};
use crate::ui::settings::model::SettingsModel;
use crate::ui::status::{RowAct, RowThumb};

impl Regions {
    /// The history window's regions: its title bar, and everything under it
    /// as the viewport its controls answer in.
    pub(in crate::ui) fn modules_history(size: LogicalSize) -> Regions {
        let title = LogicalRect { left: 0.0, top: 0.0, right: size.width, bottom: TITLE_HEIGHT };
        let nothing = LogicalRect::default();
        let viewport = LogicalRect { left: 0.0, top: TITLE_HEIGHT, right: size.width, bottom: size.height };
        Regions { title, rail: nothing, header: nothing, viewport, status: nothing, column_left: 0.0, column_width: 0.0 }
    }
}

impl SettingsView {
    /// The history window's view over `model`; the search has the focus.
    pub fn modules_history_window(model: SettingsModel, style: BarStyle, catalog: &'static Catalog) -> SettingsView {
        let mut view = SettingsView::new(model, style, catalog);
        view.size = MODULES_HISTORY_SIZE;
        view.page = Page::ModulesHistory;
        view.focus = Some(Target::ModulesHistory(WindowTarget::Search));
        view.modules = Some(HistoryWindowState::new());
        view
    }

    /// The module program hosting the window, for its caption's logo; `None`
    /// in Hexway.
    pub fn modules_set_host(&mut self, host: Option<ModuleLogo>) {
        self.host_logo = host;
    }

    /// Whether this view is the history window.
    pub fn is_modules_history(&self) -> bool {
        self.page == Page::ModulesHistory
    }

    /// The window's client size as it is now.
    pub fn modules_size(&self) -> LogicalSize {
        self.size
    }

    /// Take the history as it stands. Whether anything the window shows
    /// changed.
    pub fn modules_set_feed(&mut self, feed: HistoryWindowFeed) -> bool {
        let changed = self.modules.as_mut().is_some_and(|state| state.set_feed(feed));
        if changed {
            self.modules_drop_stale();
            self.modules_settle_focus();
        }
        changed
    }

    /// The rows moved under what was hovered, pressed or hit: until the next
    /// frame lays them out again nothing answers.
    fn modules_drop_stale(&mut self) {
        self.hits.retain(|(_, target)| !matches!(target, Target::ModulesHistory(WindowTarget::Row(_) | WindowTarget::Action(..) | WindowTarget::Dead(_))));
        let on_row = |target: Option<Target>| matches!(target, Some(Target::ModulesHistory(WindowTarget::Row(_) | WindowTarget::Action(..) | WindowTarget::Dead(_))));
        if on_row(self.hover) {
            self.hover = None;
        }
        if on_row(self.pressed) {
            self.pressed = None;
        }
    }

    /// A filter, a sort, a search or a view changed which rows show: what
    /// they hovered or pressed is let go at once, as a new list does.
    /// A confirm whose entries changed under it closes then too.
    pub(super) fn modules_flush_view_change(&mut self) {
        if self.modules.as_mut().is_some_and(HistoryWindowState::take_view_change) {
            self.modules_drop_stale();
        }
        if let Some(state) = self.modules.as_mut() {
            state.settle_confirm();
        }
        self.modules_settle_focus();
    }

    /// The keys of the rows the last frame drew, which the application asks
    /// the files and the pictures of.
    pub fn modules_on_screen(&self) -> Vec<u64> {
        self.modules.as_ref().map(|state| state.on_screen().to_vec()).unwrap_or_default()
    }

    /// Which view of the list this is: a new one starts when a filter, a
    /// sort or a search changes the rows.
    pub fn modules_generation(&self) -> u64 {
        self.modules.as_ref().map_or(0, HistoryWindowState::generation)
    }

    /// Take the pictures of the rows on screen. Whether they changed.
    pub fn modules_set_thumbs(&mut self, thumbs: Vec<(u64, RowThumb)>) -> bool {
        self.modules.as_mut().is_some_and(|state| state.set_thumbs(thumbs))
    }

    /// The copy of the row under `key` ended, or failed: the row says so.
    pub fn modules_copied(&mut self, key: u64, failed: bool, now: Instant) {
        if let Some(state) = self.modules.as_mut() {
            state.mark_copied(key, now, failed);
        }
    }

    /// Whether a row still says how its copy went at `now`: `None` when no
    /// row does; one whose time is up is let go.
    pub fn modules_copied_flash(&mut self, now: Instant) -> Option<bool> {
        self.modules.as_mut()?.settle_copied(now)
    }

    /// The list's height, which the keys and the wheel page by.
    pub(super) fn modules_viewport(&self) -> f32 {
        self.modules.as_ref().map_or(0.0, |state| state.frame(self.size, TITLE_HEIGHT).list.height())
    }

    /// The control with the focus, when it is one of the window's.
    pub(super) fn modules_focus(&self) -> Option<WindowTarget> {
        match self.focus {
            Some(Target::ModulesHistory(target)) => Some(target),
            _ => None,
        }
    }

    /// Draw the whole window.
    pub(super) fn draw_modules_history(&mut self, context: &mut RenderContext<'_>, palette: &Palette) -> Result<(), RenderError> {
        let regions = self.regions();
        let catalog = self.catalog;
        let mark = CaptionMark::of_host(self.host_logo);
        self.draw_fixed_title(context, palette, regions.title, (mark, catalog.text(MODULES_HISTORY_TITLE)), None)?;
        let Some(state) = self.modules.as_ref() else {
            return Ok(());
        };
        let own = |target: Option<Target>| match target {
            Some(Target::ModulesHistory(own)) => Some(own),
            _ => None,
        };
        let scene = Scene {
            state,
            catalog,
            palette,
            style: self.style,
            hover: own(self.hover),
            pressed: own(self.pressed),
            focus: own(self.focus),
            focus_visible: self.focus_visible,
            text_scroll: self.text_pointer.scroll(),
            size: self.size,
            title: TITLE_HEIGHT,
            now: Instant::now(),
        };
        let Drawn { hits, caret, search_layout, on_screen } = draw_history_body(context, &scene)?;
        self.caret = caret;
        self.hits.extend(hits.into_iter().map(|(bounds, target)| (bounds, Target::ModulesHistory(target))));
        if let Some(state) = self.modules.as_mut() {
            state.search_layout = search_layout;
            state.set_on_screen(on_screen);
            // This frame laid out the rows the choice made.
            state.take_view_change();
        }
        Ok(())
    }

    /// What activating a control of the history window does; `began` is when
    /// the click or the key began.
    pub(super) fn modules_activate(&mut self, target: WindowTarget, began: Instant) -> SettingsOutcome {
        let outcome = self.modules_activate_now(target, began);
        self.modules_flush_view_change();
        outcome
    }

    fn modules_activate_now(&mut self, target: WindowTarget, began: Instant) -> SettingsOutcome {
        let own = self.modules_removal_activate(target, began, false).or_else(|| self.modules_pick_activate(target, began));
        if let Some(outcome) = own.or_else(|| self.modules_colour_activate(target)) {
            return outcome;
        }
        let Some(state) = self.modules.as_mut() else {
            return SettingsOutcome::unchanged();
        };
        match target {
            WindowTarget::Filter(filter) => {
                state.select_filter(filter);
                self.focus = Some(Target::ModulesHistory(WindowTarget::Rail));
            }
            WindowTarget::Sort => state.cycle_sort(),
            WindowTarget::SearchClear | WindowTarget::ClearSearch => {
                state.clear_search();
                self.focus = Some(Target::ModulesHistory(WindowTarget::Search));
                self.caret = None;
                self.caret_generation += 1;
            }
            WindowTarget::ShowAll => {
                state.select_filter(HistoryFilter::All);
                self.focus = Some(Target::ModulesHistory(WindowTarget::Rail));
            }
            // A row the list no longer holds answers nothing.
            WindowTarget::Action(key, _) if state.row(key).is_none() => {
                return SettingsOutcome::unchanged();
            }
            // A star, in the Colours view, leaves the colour shown as it is.
            WindowTarget::Action(key, act) => {
                if !(state.colours_view() && matches!(act, RowAct::Star { .. })) {
                    state.set_cursor(Some(key));
                }
                return self.modules_do(key, act);
            }
            // The rest is the picks' (`module_history_picks`) or answers nothing.
            _ => return SettingsOutcome::unchanged(),
        }
        SettingsOutcome::redraw(true)
    }

    /// The tip the pointer's rest on a row's action icon, a segment of the
    /// view toggle or a Remove narrowed to its cross calls for, with where
    /// it sits.
    pub fn modules_tip(&self) -> Option<ConverterTip> {
        if !self.active || !self.is_modules_history() {
            return None;
        }
        let Some(Target::ModulesHistory(hovered)) = self.hover else {
            return None;
        };
        let (owner, words) = match hovered {
            WindowTarget::Action(_, act) => (ConverterTipOwner::HistoryAction(act), act.tip()),
            WindowTarget::ViewChoice(view) => {
                let key = if view == HistoryView::Grid { HISTORY_VIEW_GRID } else { HISTORY_VIEW_LIST };
                (ConverterTipOwner::HistoryView(view), key)
            }
            WindowTarget::StripRemove => (ConverterTipOwner::HistoryRemove, HISTORY_REMOVE),
            _ => return None,
        };
        let anchor = self.hits.iter().find(|(_, hit)| *hit == Target::ModulesHistory(hovered))?.0;
        // Remove has a tip only while a narrow window leaves it its cross alone.
        if hovered == WindowTarget::StripRemove && anchor.width() > BARE_REMOVE_WIDTH {
            return None;
        }
        Some(ConverterTip { owner, words: vec![self.catalog.text(words).to_owned()], chord: Vec::new(), anchor, immediate: false })
    }

    /// Whether a tip must not show now: a press is held in the history
    /// window, or the window is not the one in front.
    pub fn modules_pressed(&self) -> bool {
        self.is_modules_history() && (self.pressed.is_some() || !self.active)
    }

    /// Ask the application for `act` on the row under `key`. A copy says
    /// "Copied" only once the application tells it went through.
    pub(super) fn modules_do(&mut self, key: u64, act: RowAct) -> SettingsOutcome {
        let action = match act {
            RowAct::Edit => HistoryAction::Edit(key),
            RowAct::Open => HistoryAction::Open(key),
            RowAct::ShowInFolder => HistoryAction::ShowInFolder(key),
            RowAct::Copy | RowAct::CopyImage => HistoryAction::Copy(key),
            RowAct::CopyFile => HistoryAction::CopyFile(key),
            RowAct::Star { .. } => HistoryAction::Star(key),
        };
        SettingsOutcome::action(SettingsAction::ModulesHistory(action))
    }
}
