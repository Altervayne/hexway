//! What stands in place of the list: the welcome, which says what keeping
//! means and asks before anything is kept, and the empty panel, which says
//! why it is.

// -- Std Imports --
use std::time::Instant;

// -- Crate Imports --
use super::draw::Scene;
use super::draw_over::draw_arming;
use super::layout::{WELCOME_SIDE, WELCOME_TOP, rect};
use super::pointer::Target;
use super::win_v_line::WelcomeStop;
use super::{BoardPanel, BoardPhase};
use crate::locale::TextKey;
use crate::render::{Error as RenderError, Glyph, LogicalRect, RenderContext, TextAlignment, TextStyle};
use crate::ui::controls::{ButtonKind, ButtonState, centred_box, draw_button, draw_focus_ring, wrap};
use crate::ui::copy::{BOARD_LATE, BOARD_NO_MATCH, BOARD_NOT_NOW, BOARD_NOTHING, BOARD_NOTHING_OFF, BOARD_START_KEEPING, BOARD_TITLE};
use crate::ui::glyphs::board_glyphs::HEX_CLIP;
use crate::ui::glyphs::glyph_set::SEARCH;
use crate::ui::glyphs::glyph_tools::CLIPBOARD;
use crate::ui::start::Arming;
use crate::ui::status::{PanelAction, PanelOutcome, glyph_finish};

const LINE: f32 = 20.0;
const TITLE: f32 = 28.0;
/// The welcome: a line of its words, the gap over them, and where they begin.
pub(super) const WELCOME_LINE: f32 = LINE;
pub(super) const WELCOME_GAP: f32 = 14.0;
pub(super) const WELCOME_WORDS_TOP: f32 = WELCOME_TOP + TITLE + WELCOME_GAP;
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
            let line = scene.at(rect(WELCOME_SIDE, WELCOME_WORDS_TOP + LINE * index as f32, title.width(), LINE));
            context.draw_text(text, TextStyle::Body, line, scene.palette.text_primary, TextAlignment::Leading)?;
        }
        self.draw_win_v(context, scene)?;
        let [not_now, start] = self.welcome_buttons().map(|place| scene.at(place));
        let state = self.button_state(Target::NotNow);
        draw_button(context, scene.lit, self.style, not_now, self.catalog.text(BOARD_NOT_NOW), ButtonKind::Plain, state)?;
        let arming = self.welcome_arming();
        // Enter answers "Not now" here, so the other button shows no key.
        if self.acts.welcome_at == WelcomeStop::NotNow {
            draw_focus_ring(context, scene.palette, self.style, not_now, 4.0)?;
            let state = ButtonState { disabled: arming.is_some(), ..self.button_state(Target::StartKeeping) };
            return draw_button(context, scene.palette, self.style, start, self.catalog.text(BOARD_START_KEEPING), ButtonKind::Accent, state);
        }
        self.draw_keyed(context, scene, start, (self.catalog.text(BOARD_START_KEEPING), Target::StartKeeping), arming.is_some())?;
        arming.map_or(Ok(()), |arming| draw_arming(context, scene.palette, start, arming))
    }

    /// How the welcome's button arms, while it has not.
    pub(super) fn welcome_arming(&self) -> Option<&Arming> {
        self.acts.welcome.as_ref().filter(|arming| arming.arms_at().is_some())
    }

    /// The person said yes by an input that began at `began`.
    pub(super) fn agree(&self, began: Option<Instant>) -> PanelOutcome {
        if !self.is_armed(began) {
            return PanelOutcome::redraw(true);
        }
        PanelOutcome::asking(PanelAction::StartKeeping { win_v: self.acts.win_v.map(|line| line.ticked) })
    }

    /// Whether the welcome takes an input that began at `began`.
    pub(super) fn is_armed(&self, began: Option<Instant>) -> bool {
        self.acts.welcome.as_ref().is_none_or(|arming| began.is_some_and(|began| arming.is_armed(began)))
    }

    /// Nothing to list: the list is late, nothing was kept yet, or nothing
    /// matches. While nothing is kept until Setup is done, the line above says
    /// all there is.
    pub(super) fn draw_nothing(&self, context: &mut RenderContext<'_>, scene: Scene<'_>) -> Result<(), RenderError> {
        let empty = self.listed.items().iter().all(|item| self.is_out(item));
        let (glyph, words): (&Glyph, TextKey) = match () {
            () if self.phase == BoardPhase::Waiting => (&CLIPBOARD, BOARD_LATE),
            () if empty && self.notes.setup_unfinished => return Ok(()),
            () if empty && self.notes.off => (&CLIPBOARD, BOARD_NOTHING_OFF),
            () if empty => (&CLIPBOARD, BOARD_NOTHING),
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
