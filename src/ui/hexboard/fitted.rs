//! The panel's words measured where they size what they stand in: once for
//! those that never change, and again for the others as they do.

// -- Crate Imports --
use super::BoardPanel;
use super::layout::WELCOME_TEXT_WIDTH;
use super::lines::FILTERS;
use super::pointer::Target;
use super::toast::UndoWidths;
use crate::locale::TextKey;
use crate::render::TextStyle;
use crate::ui::controls::wrap;
use crate::ui::copy::{BOARD_NOT_NOW, BOARD_START_KEEPING, BOARD_WELCOME};

/// The widths of the words that size their own boxes.
#[derive(Clone, Debug, Default)]
pub(super) struct Fitted {
    pub(super) filters: Vec<f32>,
    pub(super) not_now: f32,
    pub(super) start_keeping: f32,
    pub(super) welcome: Vec<String>,
    /// The preview's text in lines; `None` until it is broken again.
    pub(super) preview: Option<Vec<String>>,
    /// The buttons of the lines under the head; `None` until measured again.
    pub(super) line_buttons: Option<Vec<(Target, f32)>>,
    pub(super) undo: UndoWidths,
}

impl BoardPanel {
    /// Measure the words that size their own boxes.
    pub fn fit_text(&mut self, measure: &dyn Fn(&str, TextStyle) -> f32) {
        let caption = |key: TextKey| measure(self.catalog.text(key), TextStyle::Caption);
        if self.fitted.filters.is_empty() {
            self.fitted.filters = FILTERS.iter().map(|(_, key)| caption(*key)).collect();
            self.fitted.not_now = caption(BOARD_NOT_NOW);
            self.fitted.undo = self.undo_widths(measure);
            self.fitted.start_keeping = measure(self.catalog.text(BOARD_START_KEEPING), TextStyle::CaptionStrong);
            let body = |text: &str| measure(text, TextStyle::Body);
            self.fitted.welcome = wrap(&body, self.catalog.text(BOARD_WELCOME), WELCOME_TEXT_WIDTH.min(self.size.width - 56.0));
        }
        self.fit_line_buttons(measure);
        self.fit_ask(measure);
        if self.fitted.preview.is_none() {
            self.fitted.preview = Some(self.preview_lines(&|text| measure(text, TextStyle::Body)));
        }
    }
}
