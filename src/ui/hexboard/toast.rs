//! What the list says over its foot: why something was not done, and after a
//! delete the Undo with its key, a line at its foot running out as its time
//! does. Both at once lie one over the other.

// -- Crate Imports --
use super::draw::Scene;
use super::layout::{ROW_PADDING, rect};
use super::pointer::Target;
use super::{BoardPanel, SAID_TICKS};
use crate::locale::TextKey;
use crate::render::theme::Palette;
use crate::render::{Error as RenderError, Fill, LogicalPoint, LogicalRect, RenderContext, Shadow, Shape, TextAlignment, TextStyle};
use crate::ui::controls::{ButtonKind, ChipLook, chip_chord, chord_width, control_plate, draw_button};
use crate::ui::copy::{BOARD_DELETED, BOARD_FILE_GONE, BOARD_UNDO, KEY_CTRL, KeyPart};

const HEIGHT: f32 = 36.0;
const SAID_HEIGHT: f32 = 32.0;
/// From the panel's foot.
const FOOT: f32 = 12.0;
const GAP: f32 = 10.0;
const BUTTON: f32 = 28.0;
const BUTTON_PADDING: f32 = 12.0;
const KEY_GAP: f32 = 6.0;
const DRAIN: f32 = 2.0;

/// The widths of the words of the line with the Undo: the line's, the
/// button's and its key's.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(super) struct UndoWidths {
    said: f32,
    undo: f32,
    key: f32,
}

impl BoardPanel {
    /// The share left of the time the last delete can be undone, `None` once
    /// it cannot. Returns whether that shows.
    pub fn set_undo(&mut self, share: Option<f32>) -> bool {
        std::mem::replace(&mut self.acts.undo, share) != share
    }

    /// Whether the pointer rests on the line with the Undo.
    pub fn rests_on_undo(&self) -> bool {
        matches!(self.hovered, Some(Target::Undo | Target::Toast))
    }

    /// Say `words` at the list's foot for `ticks` of the clock.
    pub fn say(&mut self, words: String, ticks: u8) {
        self.said = Some((words, ticks));
    }

    /// Say that the files of the item picked are gone.
    pub fn say_gone(&mut self) {
        self.say(self.catalog.text(BOARD_FILE_GONE).to_owned(), SAID_TICKS);
    }

    /// The chips of a chord.
    pub(super) fn keys(&self, keys: &[TextKey]) -> Vec<KeyPart> {
        keys.iter().map(|key| KeyPart { text: self.catalog.text(*key).to_owned(), pointer: None }).collect()
    }

    /// The chips of Ctrl and `letter`.
    pub(super) fn control_and(&self, letter: &str) -> Vec<KeyPart> {
        let mut keys = self.keys(&[KEY_CTRL]);
        keys.push(KeyPart { text: letter.to_owned(), pointer: None });
        keys
    }

    pub(super) fn undo_widths(&self, measure: &dyn Fn(&str, TextStyle) -> f32) -> UndoWidths {
        let caption = |key: TextKey| measure(self.catalog.text(key), TextStyle::Caption).ceil() + 1.0;
        UndoWidths { said: caption(BOARD_DELETED), undo: caption(BOARD_UNDO), key: chord_width(&self.control_and("Z"), measure) }
    }

    /// The line with the Undo and its button, while a delete can be undone.
    pub(super) fn undo_boxes(&self) -> Option<(LogicalRect, LogicalRect)> {
        self.acts.undo?;
        let widths = self.fitted.undo;
        let button = BUTTON_PADDING * 2.0 + widths.undo + KEY_GAP + widths.key;
        let width = 12.0 + widths.said + GAP + button + 6.0;
        let (list, _) = self.layout().list();
        let plate = rect((list.left + (list.width() - width) / 2.0).round(), list.bottom - FOOT - HEIGHT, width, HEIGHT);
        Some((plate, rect(plate.right - 6.0 - button, plate.top + (HEIGHT - BUTTON) / 2.0, button, BUTTON)))
    }

    pub(super) fn draw_toasts(&self, context: &mut RenderContext<'_>, scene: Scene<'_>) -> Result<(), RenderError> {
        let opaque = self.opaque(scene.palette);
        let mut foot = self.layout().list().0.bottom - FOOT;
        if let Some((plate, button)) = self.undo_boxes() {
            foot = plate.top - GAP;
            self.draw_undo(context, opaque, (scene.at(plate), scene.at(button)))?;
        }
        let Some((words, _)) = &self.said else {
            return Ok(());
        };
        let (list, _) = self.layout().list();
        let room = list.width() - ROW_PADDING * 2.0;
        let width = (context.measure_text(words, TextStyle::Caption).width.ceil() + 21.0).min(room);
        let chip = scene.at(rect(list.left + (list.width() - width) / 2.0, foot - SAID_HEIGHT, width, SAID_HEIGHT));
        self.draw_raised(context, opaque, chip, 6.0)?;
        let text = LogicalRect { left: chip.left + 10.0, right: chip.right - 10.0, ..chip };
        context.draw_text(words, TextStyle::Caption, text, opaque.text_primary, TextAlignment::Leading)
    }

    fn draw_undo(&self, context: &mut RenderContext<'_>, palette: &Palette, (plate, button): (LogicalRect, LogicalRect)) -> Result<(), RenderError> {
        self.draw_raised(context, palette, plate, 6.0)?;
        let words = LogicalRect { left: plate.left + 12.0, right: button.left, ..plate };
        context.draw_text(self.catalog.text(BOARD_DELETED), TextStyle::Caption, words, palette.text_primary, TextAlignment::Leading)?;
        draw_button(context, palette, self.style, button, "", ButtonKind::Plain, self.button_state(Target::Undo))?;
        let undo = LogicalRect { left: button.left + BUTTON_PADDING, ..button };
        context.draw_text(self.catalog.text(BOARD_UNDO), TextStyle::Caption, undo, palette.text_primary, TextAlignment::Leading)?;
        let key = (undo.left + self.fitted.undo.undo + KEY_GAP, (button.top + button.bottom) / 2.0);
        chip_chord(context, (palette, self.style), &self.control_and("Z"), key, ChipLook::LIST)?;
        let share = self.acts.undo.unwrap_or(0.0).clamp(0.0, 1.0);
        let run = LogicalRect { left: plate.left + 6.0, right: plate.left + 6.0 + (plate.width() - 12.0) * share, top: plate.bottom - DRAIN, ..plate };
        context.fill_rect(run, palette.accent)
    }

    /// The colours of what lies over the panel, which glass never shows
    /// through.
    pub(super) fn opaque<'a>(&'a self, palette: &'a Palette) -> &'a Palette {
        self.frame.glass.as_deref().map_or(palette, |glass| &glass.opaque)
    }

    /// A plate over the panel, with its shadow.
    pub(super) fn draw_raised(&self, context: &mut RenderContext<'_>, palette: &Palette, plate: LogicalRect, radius: f32) -> Result<(), RenderError> {
        let shape: Shape = control_plate(self.style, plate, radius);
        context.draw_shadow(&[shape], Shadow { offset: LogicalPoint { x: 0.0, y: 2.0 }, blur: 8.0, color: palette.shadow_key })?;
        context.fill_shape(&shape, Fill::Solid(palette.surface_raised))?;
        context.outline_shape(&shape, palette.stroke_strong)
    }
}
