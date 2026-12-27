//! Building the settings window's state and taking a fresh model into it.

// -- Std Imports --
use std::time::Instant;

// -- Crate Imports --
use super::band_list::BandEditing;
use super::history::{History, Step};
use super::layout::ContentLayout;
use super::{Page, SETTINGS_SIZE, SettingsModel, SettingsView, Target, colours, copy, rows};
use crate::config::BarStyle;
use crate::locale::Catalog;
use crate::render::MotionScale;
use crate::ui::controls::{TextEdit, TextPointer};
use crate::ui::copy::Phrase;

impl SettingsView {
    /// The window's state over `model`, on Appearance, the focus on the rail.
    pub fn new(model: SettingsModel, style: BarStyle, catalog: &'static Catalog) -> SettingsView {
        SettingsView {
            catalog,
            style,
            size: SETTINGS_SIZE,
            model,
            page: Page::Appearance,
            history: History::new(Step::page(Page::Appearance, Some(Target::Nav(Page::Appearance)))),
            fresh: true,
            rail_scroll: 0.0,
            rail_limit: 0.0,
            rail_reveal: true,
            list_closed_here: false,
            pointer_at: None,
            selected: None,
            scroll: 0.0,
            layout: ContentLayout::default(),
            hits: Vec::new(),
            listed_apps: None,
            hover: None,
            room_play: None,
            pictures: Default::default(),
            pressed: None,
            thumb_grab: 0.0,
            focus: Some(Target::Nav(Page::Appearance)),
            beyond: Default::default(),
            active: true,
            maximized: false,
            search: TextEdit::default(),
            search_hits: Vec::new(),
            field: None,
            capture: None,
            confirm: None,
            sheet: None,
            note: None,
            swap: None,
            status: None,
            band: BandEditing::default(),
            colours: colours::ColoursState::default(),
            pending_row: None,
            landing: None,
            anchor: None,
            last_captured: None,
            focus_visible: false,
            caret: None,
            caret_generation: 0,
            caret_blink: None,
            motion_scale: MotionScale::Full,
            text_pointer: TextPointer::default(),
            review_rows: Default::default(),
            text_menu: None,
            ring_input: Default::default(),
            text_menu_hits: Vec::new(),
            history_state: None,
            converter: None,
            modules: None,
            details: None,
            host_logo: None,
        }
    }

    /// Take a fresh model. A field whose row `config.ini` now locks loses
    /// what was typed in it, and says so.
    pub fn set_model(&mut self, mut model: SettingsModel) {
        model.editor.keep_view(std::mem::take(&mut self.model.editor.view));
        model.shortcuts.keep_view(std::mem::take(&mut self.model.shortcuts.view));
        model.modules.view = self.model.modules.view;
        let ring = std::mem::take(&mut self.model.ring);
        model.ring.keep_view(ring.view.clone());
        // The countdown's field stays open while it holds the focus, whatever
        // the application tells of Hexsnap's file meanwhile.
        let editing_countdown = self.field.as_ref().is_some_and(|field| field.row == Some(rows::RowId::Countdown));
        model.screen_tools.snap.countdown_field = editing_countdown || self.model.screen_tools.snap.countdown_field;
        model.screen_tools.board.adding = self.model.screen_tools.board.adding;
        // The ground the Colours page previews is the window's own choice.
        model.colours.previewing = self.model.colours.previewing;
        if (&model.export_review, &model.import_preview) != (&self.model.export_review, &self.model.import_preview) {
            self.review_rows.forget();
        }
        self.beyond.forget();
        self.model = model;
        self.follow_ring(&ring);
        if let Some(state) = self.history_state.as_mut() {
            state.follow(&self.model.screen_tools);
        }
        self.follow_screens();
        self.follow_record();
        let locked = self
            .field
            .as_ref()
            .and_then(|field| field.row)
            .and_then(rows::spec_of)
            .and_then(|spec| spec.key)
            .is_some_and(|key| self.model.settings.is_locked(key));
        if locked {
            self.field = None;
            self.announce(Phrase::new(copy::NOW_SET_BY_CONFIG), None, Instant::now());
        }
    }
}
