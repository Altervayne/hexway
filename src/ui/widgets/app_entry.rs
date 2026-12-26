//! The entries of the menu bar of the app in front, after its name on a top
//! bar: each opens its own menu on the press, and the double arrow after them
//! the ones with no room. Each cell is as wide as its words.

// -- Std Imports --
use std::cell::RefCell;
use std::rc::Rc;

// -- Crate Imports --
use crate::render::{Error as RenderError, LogicalRect, RenderContext, TextAlignment, TextStyle};
use crate::ui::bar::WidgetFrame;
use crate::ui::widget::{AppMenuPart, Widget, WidgetAction};

/// The style an entry is drawn in, and the double arrow's.
pub const APP_ENTRY_TEXT: TextStyle = TextStyle::BarMenu;
const REST_TEXT: TextStyle = TextStyle::BarValue;
const REST: &str = ">>";
/// The inset at each end of a cell, and its words' box.
const INSET: f32 = 8.0;
const LINE: f32 = 18.0;

/// The entries a top bar shows, each with the room it takes along the bar, in
/// DIPs, and the double arrow's room.
#[derive(Clone, Default, PartialEq, Eq)]
pub struct AppEntries {
    entries: Vec<(String, u16)>,
    rest: u16,
}

impl AppEntries {
    /// The entries `words`, by `measure`; none past what their places count.
    pub fn new(words: Vec<String>, measure: impl Fn(&str, TextStyle) -> f32) -> AppEntries {
        let room = |words: &str, style| (INSET * 2.0 + measure(words, style).ceil() + 1.0).min(f32::from(u16::MAX)) as u16;
        let rest = room(REST, REST_TEXT);
        let entries = words.into_iter().take(usize::from(u8::MAX)).map(|words| (room(&words, APP_ENTRY_TEXT), words));
        AppEntries { entries: entries.map(|(room, words)| (words, room)).collect(), rest }
    }

    /// Whether they are the entries `words`.
    pub fn say(&self, words: &[String]) -> bool {
        self.entries.iter().map(|(own, _)| own).eq(words)
    }

    /// The room of each entry, and of the double arrow, when there are any.
    pub(in crate::ui) fn rooms(&self) -> Option<(impl Iterator<Item = u16>, u16)> {
        (!self.entries.is_empty()).then(|| (self.entries.iter().map(|(_, room)| *room), self.rest))
    }
}

/// One entry's cell, or the double arrow's.
pub(in crate::ui) struct AppEntryCell {
    part: AppMenuPart,
    shown: Rc<RefCell<AppEntries>>,
}

impl AppEntryCell {
    pub(in crate::ui) fn new(part: AppMenuPart, shown: Rc<RefCell<AppEntries>>) -> AppEntryCell {
        AppEntryCell { part, shown }
    }
}

impl Widget for AppEntryCell {
    fn is_interactive(&self) -> bool {
        true
    }

    fn on_click(&self) -> WidgetAction {
        WidgetAction::OpenAppMenu(self.part)
    }

    fn draw(&self, context: &mut RenderContext<'_>, frame: &WidgetFrame<'_>) -> Result<(), RenderError> {
        let shown = self.shown.borrow();
        let (words, style) = match self.part {
            AppMenuPart::Entry(slot) => match shown.entries.get(usize::from(slot)) {
                Some((words, _)) => (words.as_str(), APP_ENTRY_TEXT),
                None => return Ok(()),
            },
            AppMenuPart::Name | AppMenuPart::Rest => (REST, REST_TEXT),
        };
        let bounds = frame.bounds;
        let middle = (bounds.top + bounds.bottom) / 2.0;
        let room = LogicalRect { left: bounds.left + INSET, top: middle - LINE / 2.0, right: bounds.right - INSET, bottom: middle + LINE / 2.0 };
        context.draw_text(words, style, room, frame.look.palette.text_primary, TextAlignment::Leading)
    }
}
