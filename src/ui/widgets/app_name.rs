//! The name of the app in front on a top bar's screen, in semibold with a
//! chevron after it: the whole of it opens the menu of that app's window, on
//! the press. As wide as its words; a name longer than its room is cut, the
//! chevron staying, alone when no letters fit. Before the app's own menus it
//! is whole and has no chevron, and opens the same menu.

// -- Std Imports --
use std::cell::RefCell;
use std::rc::Rc;

// -- Crate Imports --
use crate::render::{Error as RenderError, GlyphFinish, LogicalRect, RenderContext, TextAlignment, TextStyle};
use crate::ui::bar::WidgetFrame;
use crate::ui::glyphs::glyph_tools::CHEVRON_DOWN;
use crate::ui::widget::{AppMenuPart, Widget, WidgetAction};

/// The style the name is drawn in.
pub const APP_NAME_TEXT: TextStyle = TextStyle::BarValue;
/// The inset at each end, the gap before the chevron, and the chevron's side.
const INSET: f32 = 8.0;
const CHEVRON_GAP: f32 = 5.0;
const CHEVRON: f32 = 12.0;
const CHEVRON_INK: f32 = 0.85;
/// The name's box.
const LINE: f32 = 18.0;
/// The least of a cut name's cell: two or three letters and the chevron.
pub(in crate::ui) const LEAST_NAME: f32 = 56.0;
/// The cell with no room for that: the chevron alone, as wide as a tray cell.
pub(in crate::ui) const CHEVRON_ALONE: f32 = 28.0;

/// An app's name as a top bar shows it, and the room the whole of it takes
/// along the bar, in DIPs.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct AppName {
    text: String,
    pub(in crate::ui) full: u16,
}

impl AppName {
    /// The name `text`, `measured` wide in `APP_NAME_TEXT`.
    pub fn new(text: String, measured: f32) -> AppName {
        let full = (INSET * 2.0 + measured.ceil() + 1.0 + CHEVRON_GAP + CHEVRON).min(f32::from(u16::MAX)) as u16;
        AppName { text, full }
    }

    pub fn text(&self) -> &str {
        &self.text
    }

    /// The room of a whole name `full` wide without its chevron.
    pub(in crate::ui) fn without_chevron(full: f32) -> f32 {
        full - CHEVRON_GAP - CHEVRON
    }
}

pub(in crate::ui) struct AppNameCell {
    shown: Rc<RefCell<Option<AppName>>>,
}

impl AppNameCell {
    pub(in crate::ui) fn new(shown: Rc<RefCell<Option<AppName>>>) -> AppNameCell {
        AppNameCell { shown }
    }
}

impl Widget for AppNameCell {
    fn is_interactive(&self) -> bool {
        true
    }

    fn on_click(&self) -> WidgetAction {
        WidgetAction::OpenAppMenu(AppMenuPart::Name)
    }

    fn draw(&self, context: &mut RenderContext<'_>, frame: &WidgetFrame<'_>) -> Result<(), RenderError> {
        let shown = self.shown.borrow();
        let Some(name) = shown.as_ref() else {
            return Ok(());
        };
        let ink = frame.look.palette.text_primary;
        let finish = if frame.look.spec.is_console() { GlyphFinish::Square } else { GlyphFinish::Round };
        let bounds = frame.bounds;
        let middle = (bounds.top + bounds.bottom) / 2.0;
        // Its compact footprint: the app's own menus follow it.
        if frame.compact {
            let room = LogicalRect { left: bounds.left + INSET, top: middle - LINE / 2.0, right: bounds.right - INSET, bottom: middle + LINE / 2.0 };
            return context.draw_text(&name.text, APP_NAME_TEXT, room, ink, TextAlignment::Leading);
        }
        let chevron = LogicalRect {
            left: bounds.right - INSET - CHEVRON,
            top: middle - CHEVRON / 2.0,
            right: bounds.right - INSET,
            bottom: middle + CHEVRON / 2.0,
        };
        let room = LogicalRect {
            left: bounds.left + INSET,
            top: middle - LINE / 2.0,
            right: chevron.left - CHEVRON_GAP,
            bottom: middle + LINE / 2.0,
        };
        let whole = bounds.right - bounds.left >= f32::from(name.full);
        if whole || bounds.right - bounds.left >= LEAST_NAME {
            context.draw_text(&name.text, APP_NAME_TEXT, room, ink, TextAlignment::Leading)?;
        }
        context.stroke_glyph(&CHEVRON_DOWN, chevron, ink.with_alpha(CHEVRON_INK), finish)
    }
}
