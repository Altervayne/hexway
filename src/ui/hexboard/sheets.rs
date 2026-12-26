//! What stands in place of the list: the welcome, which says what keeping
//! means and asks before anything is kept, and the empty panel, which says
//! why it is.

// -- Crate Imports --
use super::draw::Scene;
use super::layout::{WELCOME_SIDE, WELCOME_TOP, rect};
use super::pointer::Target;
use super::{BoardPanel, BoardPhase};
use crate::locale::TextKey;
use crate::render::{Error as RenderError, Glyph, LogicalRect, RenderContext, TextAlignment, TextStyle};
use crate::ui::controls::{ButtonKind, centred_box, draw_button, wrap};
use crate::ui::copy::{BOARD_LATE, BOARD_NO_MATCH, BOARD_NOT_NOW, BOARD_NOTHING, BOARD_START_KEEPING, BOARD_TITLE};
use crate::ui::glyphs::board_glyphs::HEX_CLIP;
use crate::ui::glyphs::glyph_set::SEARCH;
use crate::ui::glyphs::glyph_tools::CLIPBOARD;
use crate::ui::status::glyph_finish;

const LINE: f32 = 20.0;
const TITLE: f32 = 28.0;
const GAP: f32 = 14.0;
/// The Enter key's chip in the button, no narrower than its word.
const KEY_ROOM: f32 = 44.0;
/// The empty panel: its glyph, the gap under it, the widest its words run.
const EMPTY_GLYPH: f32 = 32.0;
const EMPTY_GAP: f32 = 10.0;
const EMPTY_WIDTH: f32 = 340.0;

impl BoardPanel {
    /// Where "Not now" and "Start keeping" are.
    pub(super) fn welcome_buttons(&self) -> [LogicalRect; 2] {
        self.layout().welcome_buttons(self.fitted.not_now, (self.fitted.start_keeping, KEY_ROOM))
    }

    pub(super) fn draw_welcome(&self, context: &mut RenderContext<'_>, scene: Scene<'_>) -> Result<(), RenderError> {
        let title = scene.at(rect(WELCOME_SIDE, WELCOME_TOP, self.size.width - WELCOME_SIDE * 2.0, TITLE));
        let glyph = LogicalRect { right: title.left + TITLE, ..title };
        context.stroke_glyph(&HEX_CLIP, glyph, scene.palette.accent, glyph_finish(self.style))?;
        let words = LogicalRect { left: glyph.right + 8.0, ..title };
        context.draw_text(self.catalog.text(BOARD_TITLE), TextStyle::Heading, words, scene.palette.text_primary, TextAlignment::Leading)?;
        for (index, text) in self.fitted.welcome.iter().enumerate() {
            let line = LogicalRect { top: title.bottom + GAP + LINE * index as f32, bottom: title.bottom + GAP + LINE * (index + 1) as f32, ..title };
            context.draw_text(text, TextStyle::Body, line, scene.palette.text_primary, TextAlignment::Leading)?;
        }
        let [not_now, start] = self.welcome_buttons().map(|place| scene.at(place));
        let state = self.button_state(Target::NotNow);
        draw_button(context, scene.lit, self.style, not_now, self.catalog.text(BOARD_NOT_NOW), ButtonKind::Plain, state)?;
        self.draw_keyed(context, scene, start, (self.catalog.text(BOARD_START_KEEPING), Target::StartKeeping))
    }

    /// Nothing to list: the list is late, nothing was kept yet, or nothing
    /// matches.
    pub(super) fn draw_nothing(&self, context: &mut RenderContext<'_>, scene: Scene<'_>) -> Result<(), RenderError> {
        let (glyph, words): (&Glyph, TextKey) = match () {
            () if self.phase == BoardPhase::Waiting => (&CLIPBOARD, BOARD_LATE),
            () if self.listed.items().is_empty() => (&CLIPBOARD, BOARD_NOTHING),
            () => (&SEARCH, BOARD_NO_MATCH),
        };
        let body = scene.at(self.layout().body());
        let lines = wrap(&|text| context.measure_text(text, TextStyle::Body).width, self.catalog.text(words), EMPTY_WIDTH);
        let height = EMPTY_GLYPH + EMPTY_GAP + LINE * lines.len() as f32;
        let (middle, top) = ((body.left + body.right) / 2.0, body.top + (body.height() - height) / 2.0);
        let mark = rect(middle - EMPTY_GLYPH / 2.0, top, EMPTY_GLYPH, EMPTY_GLYPH);
        context.stroke_glyph(glyph, centred_box(mark, EMPTY_GLYPH), scene.palette.text_tertiary, glyph_finish(self.style))?;
        for (index, text) in lines.iter().enumerate() {
            let line = rect(body.left, mark.bottom + EMPTY_GAP + LINE * index as f32, body.width(), LINE);
            context.draw_text(text, TextStyle::Body, line, scene.palette.text_secondary, TextAlignment::Center)?;
        }
        Ok(())
    }
}
