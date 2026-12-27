//! The lines under the head: how the history stands, and what the person can
//! answer. The most important few show at once; a passing word about the last
//! copy gives way first.

// -- Crate Imports --
use super::acts::{BoardAct, asking};
use super::draw::Scene;
use super::layout::rect;
use super::pointer::Target;
use super::words::size_words;
use super::BoardPanel;
use crate::locale::TextKey;
use crate::render::{Error as RenderError, Glyph, LogicalRect, RenderContext, TextAlignment, TextStyle};
use crate::ui::controls::{ButtonKind, ChipLook, centred_box, chip_chord, draw_button};
use crate::ui::copy::{
    BOARD_HELD, BOARD_HELD_KEEP, BOARD_HELD_REMOVE, BOARD_IN_USE, BOARD_LEFT_LIST, BOARD_KEY_LOST, BOARD_OFF, BOARD_PIN_FULL, BOARD_PRESENTING,
    BOARD_PRESENTING_KEY, BOARD_REBUILT, BOARD_RESUME, BOARD_SETUP_UNFINISHED, BOARD_TOLD, BOARD_TOO_LARGE, BOARD_TURN_ON, BOARD_UNSAVED, BOARD_WITHHELD, KEY_CTRL, KEY_SPACE,
};
use crate::ui::glyphs::board_glyphs::{EYE_OFF, SHIELD};
use crate::ui::glyphs::editor_glyphs::WARNING;
use crate::ui::glyphs::glyph_edit::PIN;
use crate::ui::glyphs::glyph_set::LOCK;
use crate::ui::glyphs::status_glyphs::PAUSE;
use crate::ui::status::{PanelOutcome, glyph_finish};

const LINE: f32 = 29.0;
/// A line with a button.
const TALL: f32 = 41.0;
const BUTTON: f32 = 28.0;
const BUTTON_PADDING: f32 = 12.0;
const GAP: f32 = 8.0;
/// The most lines shown at once.
const MOST: usize = 3;

/// Until when nothing is kept.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BoardPaused {
    /// Until this moment, in UTC milliseconds since 1970.
    Until(u64),
    UntilResumed,
}

/// How the history stands, as the application knows it.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct BoardNotes {
    /// Nothing is kept, so there is nothing to pause: a line says so, with the
    /// way to turn it on, unless Setup is why.
    pub off: bool,
    /// Nothing is kept until Setup has finished with the install.
    pub setup_unfinished: bool,
    pub paused: Option<BoardPaused>,
    /// The copy on the clipboard was marked private by its program.
    pub withheld: bool,
    /// The copy on the clipboard is too large, and its bytes.
    pub too_large: Option<u64>,
    /// The history is not written.
    pub unsaved: bool,
    /// Another program holds the file of an item that was removed.
    pub in_use: bool,
    /// A clear took the items and not yet the old list of them.
    pub list_left: bool,
    /// The history before this one could not be opened.
    pub key_lost: bool,
    /// The list was put together again, and its pins may be lost.
    pub rebuilt: bool,
    /// How many items wait for the person past the limits.
    pub held: usize,
}

/// One line, the last to give way first.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum HeadLine {
    SetupUnfinished,
    Off,
    Paused,
    Presenting,
    Withheld,
    TooLarge,
    ListLeft,
    InUse,
    Unsaved,
    KeyLost,
    Rebuilt,
    Held,
    PinFull,
}

/// Where a line lies, and its buttons from the right.
pub(super) struct LineBox {
    pub(super) line: HeadLine,
    pub(super) bounds: LogicalRect,
    pub(super) buttons: Vec<(Target, LogicalRect)>,
}

/// The lines that give way, the first one first, when there are too many.
const GIVING_WAY: [HeadLine; 7] = [
    HeadLine::Withheld,
    HeadLine::TooLarge,
    HeadLine::Presenting,
    HeadLine::Paused,
    HeadLine::ListLeft,
    HeadLine::InUse,
    HeadLine::Held,
];

impl HeadLine {
    fn buttons(self) -> &'static [Target] {
        match self {
            HeadLine::Off => &[Target::TurnOn],
            HeadLine::Paused => &[Target::Resume],
            HeadLine::KeyLost | HeadLine::Rebuilt => &[Target::Told],
            HeadLine::Held => &[Target::Held { remove: true }, Target::Held { remove: false }],
            _ => &[],
        }
    }

    pub(super) fn height(self) -> f32 {
        if self.buttons().is_empty() { LINE } else { TALL }
    }

    fn glyph(self) -> &'static Glyph {
        match self {
            HeadLine::Off | HeadLine::Paused => &PAUSE,
            HeadLine::Presenting => &EYE_OFF,
            HeadLine::Withheld => &SHIELD,
            HeadLine::SetupUnfinished | HeadLine::TooLarge | HeadLine::ListLeft | HeadLine::InUse | HeadLine::Unsaved | HeadLine::Rebuilt | HeadLine::Held => &WARNING,
            HeadLine::KeyLost => &LOCK,
            HeadLine::PinFull => &PIN,
        }
    }

    fn is_critical(self) -> bool {
        matches!(self, HeadLine::SetupUnfinished | HeadLine::Unsaved | HeadLine::KeyLost)
    }
}

impl BoardPanel {
    /// How the history stands now. Returns whether that shows.
    pub fn set_notes(&mut self, notes: BoardNotes) -> bool {
        let changed = self.notes != notes;
        if changed {
            self.notes = notes;
            self.lines_changed();
        }
        changed
    }

    /// The lines under the head changed: what lies under them moves.
    pub(super) fn lines_changed(&mut self) {
        (self.fitted.line_buttons, self.fitted.preview) = (None, None);
        self.keep_scroll_in_bounds();
    }

    /// The lines shown, in their order.
    pub(super) fn head_lines(&self) -> Vec<HeadLine> {
        let notes = &self.notes;
        let mut lines: Vec<HeadLine> = [
            (notes.setup_unfinished, HeadLine::SetupUnfinished),
            (notes.off && !notes.setup_unfinished, HeadLine::Off),
            (notes.paused.is_some(), HeadLine::Paused),
            (self.presenting, HeadLine::Presenting),
            (notes.withheld, HeadLine::Withheld),
            (notes.too_large.is_some(), HeadLine::TooLarge),
            (notes.list_left, HeadLine::ListLeft),
            (notes.in_use, HeadLine::InUse),
            (notes.unsaved, HeadLine::Unsaved),
            (notes.key_lost, HeadLine::KeyLost),
            (notes.rebuilt, HeadLine::Rebuilt),
            (notes.held > 0, HeadLine::Held),
            (self.acts.pin_full > 0, HeadLine::PinFull),
        ]
        .into_iter()
        .filter_map(|(shows, line)| shows.then_some(line))
        .collect();
        for line in GIVING_WAY {
            if lines.len() > MOST {
                lines.retain(|shown| *shown != line);
            }
        }
        lines
    }

    pub(super) fn line_words(&self, line: HeadLine) -> String {
        let catalog = self.catalog;
        let text = |key: TextKey| catalog.text(key).to_owned();
        match line {
            HeadLine::SetupUnfinished => text(BOARD_SETUP_UNFINISHED),
            HeadLine::Off => text(BOARD_OFF),
            HeadLine::Paused => self.clock.paused_words(self.notes.paused.unwrap_or(BoardPaused::UntilResumed), catalog),
            HeadLine::Presenting => text(BOARD_PRESENTING),
            HeadLine::Withheld => text(BOARD_WITHHELD),
            HeadLine::TooLarge => catalog.fill(BOARD_TOO_LARGE, [&size_words(self.notes.too_large.unwrap_or(0), catalog)]),
            HeadLine::ListLeft => text(BOARD_LEFT_LIST),
            HeadLine::InUse => text(BOARD_IN_USE),
            HeadLine::Unsaved => text(BOARD_UNSAVED),
            HeadLine::KeyLost => text(BOARD_KEY_LOST),
            HeadLine::Rebuilt => text(BOARD_REBUILT),
            HeadLine::Held => catalog.count(BOARD_HELD, self.notes.held, []),
            HeadLine::PinFull => text(BOARD_PIN_FULL),
        }
    }

    pub(super) fn line_button_words(&self, target: Target) -> String {
        match target {
            Target::Resume => self.catalog.text(BOARD_RESUME).to_owned(),
            Target::TurnOn => self.catalog.text(BOARD_TURN_ON).to_owned(),
            Target::Told => self.catalog.text(BOARD_TOLD).to_owned(),
            Target::Held { remove: true } => self.catalog.fill(BOARD_HELD_REMOVE, [&self.notes.held.to_string()]),
            _ => self.catalog.text(BOARD_HELD_KEEP).to_owned(),
        }
    }

    /// Measure the words of the lines' buttons, once.
    pub(super) fn fit_line_buttons(&mut self, measure: &dyn Fn(&str, TextStyle) -> f32) {
        if self.fitted.line_buttons.is_some() {
            return;
        }
        let targets = self.head_lines().into_iter().flat_map(HeadLine::buttons);
        let width = |target| measure(&self.line_button_words(target), TextStyle::Caption).ceil() + BUTTON_PADDING * 2.0;
        self.fitted.line_buttons = Some(targets.map(|target| (*target, width(*target))).collect());
    }

    /// Where each line lies, and its buttons once they were measured.
    pub(super) fn line_boxes(&self) -> Vec<LineBox> {
        let area = self.layout().notice_area();
        let widths = self.fitted.line_buttons.as_deref().unwrap_or_default();
        let mut top = area.top;
        let place = |line: HeadLine| {
            let bounds = rect(area.left, top, area.width(), line.height());
            top = bounds.bottom;
            let mut right = bounds.right - GAP;
            let mut buttons = Vec::new();
            for target in line.buttons().iter().rev() {
                let Some((_, width)) = widths.iter().find(|(known, _)| known == target) else {
                    continue;
                };
                buttons.push((*target, rect(right - width, bounds.top + 6.0, *width, BUTTON)));
                right -= width + GAP;
            }
            LineBox { line, bounds, buttons }
        };
        self.head_lines().into_iter().map(place).collect()
    }

    /// Do what a button of a line says.
    pub(super) fn answer_line(&mut self, target: Target) -> PanelOutcome {
        match target {
            Target::Resume => asking(BoardAct::Resume),
            Target::TurnOn => asking(BoardAct::AskToKeep),
            Target::Told => asking(BoardAct::Told),
            Target::Held { remove } => asking(BoardAct::AnswerHeld { remove }),
            _ => PanelOutcome::redraw(false),
        }
    }

    pub(super) fn draw_head_lines(&self, context: &mut RenderContext<'_>, scene: Scene<'_>) -> Result<(), RenderError> {
        let (palette, ink) = (scene.palette, scene.lit);
        for LineBox { line, bounds, buttons } in self.line_boxes() {
            let place = scene.at(bounds);
            context.fill_rect(place, palette.surface_control)?;
            context.fill_rect(LogicalRect { top: place.bottom - 1.0, ..place }, palette.stroke_subtle)?;
            let glyph = LogicalRect { left: place.left + 12.0, right: place.left + 26.0, ..centred_box(place, 14.0) };
            let colour = if line.is_critical() { ink.written.critical } else { ink.text_secondary };
            context.stroke_glyph(line.glyph(), glyph, colour, glyph_finish(self.style))?;
            let right = buttons.last().map_or(place.right - 12.0, |(_, button)| scene.at(*button).left - GAP);
            let words = LogicalRect { left: glyph.right + 8.0, right, ..place };
            context.draw_text(&self.line_words(line), TextStyle::Caption, words, ink.text_primary, TextAlignment::Leading)?;
            if line == HeadLine::Presenting {
                self.draw_reveal_key(context, scene, words)?;
            }
            for (target, button) in buttons {
                let words = self.line_button_words(target);
                draw_button(context, ink, self.style, scene.at(button), &words, ButtonKind::Plain, self.button_state(target))?;
            }
        }
        Ok(())
    }

    /// After the words of a presentation, the key that shows one item.
    fn draw_reveal_key(&self, context: &mut RenderContext<'_>, scene: Scene<'_>, line: LogicalRect) -> Result<(), RenderError> {
        let ink = scene.lit;
        let width = |context: &RenderContext<'_>, text: &str| context.measure_text(text, TextStyle::Caption).width.ceil() + 1.0;
        let left = line.left + width(context, self.catalog.text(BOARD_PRESENTING));
        let dash = LogicalRect { left, right: left + width(context, " - "), ..line };
        context.draw_text(" - ", TextStyle::Caption, dash, ink.text_tertiary, TextAlignment::Leading)?;
        let keys = self.keys(&[KEY_CTRL, KEY_SPACE]);
        let chord = chip_chord(context, (ink, self.style), &keys, (dash.right + 4.0, (line.top + line.bottom) / 2.0), ChipLook::LIST)?;
        let rest = LogicalRect { left: chord + 6.0, ..line };
        context.draw_text(self.catalog.text(BOARD_PRESENTING_KEY), TextStyle::Caption, rest, ink.text_tertiary, TextAlignment::Leading)
    }
}
