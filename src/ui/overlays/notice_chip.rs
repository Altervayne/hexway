//! A chip that floats by a bar with one line and up to two buttons: the line
//! a new screen's bar says, the countdown of a change that keeps or reverts,
//! the first line a popped-out bar says, Move bar's hint. It never takes the
//! focus; a click on a button is all it answers. It is as wide as its words,
//! within the width the screen leaves it.

// -- Crate Imports --
use crate::config::BarStyle;
use crate::render::theme::Palette;
use crate::render::{
    Error as RenderError, Fill, LogicalPoint, LogicalRect, MeasureContext, RenderContext, Shadow,
    Shape, TextAlignment, TextStyle,
};
use crate::ui::PointerEvent;

/// The chip's height, the margin its elevation is drawn in, a button's
/// height and padding, and the gap between parts.
const HEIGHT: f32 = 32.0;
const MARGIN: f32 = 8.0;
const BUTTON_HEIGHT: f32 = 22.0;
const BUTTON_PADDING: f32 = 8.0;
const GAP: f32 = 8.0;
/// The widest a chip grows for its words, and the room its line takes on
/// top of the words.
pub(super) const WIDEST: f32 = 600.0;
pub(super) const LINE_ROOM: f32 = 12.0 + GAP + 4.0;

/// A button on the chip.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct NoticeButton {
    pub label: String,
    /// The accent button: the one that keeps.
    pub accent: bool,
}

/// The chip as drawn.
#[derive(Clone, Debug, PartialEq)]
pub struct NoticeChip {
    line: String,
    buttons: Vec<NoticeButton>,
    style: BarStyle,
    hits: Vec<(LogicalRect, usize)>,
    hover: Option<usize>,
    pressed: Option<usize>,
}

impl NoticeChip {
    pub fn new(line: String, buttons: Vec<NoticeButton>, style: BarStyle) -> NoticeChip {
        NoticeChip {
            line,
            buttons,
            style,
            hits: Vec::new(),
            hover: None,
            pressed: None,
        }
    }

    /// Say `line` instead; reports whether it changed.
    pub fn set_line(&mut self, line: String) -> bool {
        std::mem::replace(&mut self.line, line.clone()) != line
    }

    /// The window's size in DIPs, at most `maximum_width` wide: the chip and
    /// the margin around it.
    pub fn window_size(&self, measure: &MeasureContext<'_>, maximum_width: f32) -> (f32, f32) {
        let caption = |text: &str| measure.measure_text(text, TextStyle::Caption).width.ceil();
        let buttons: f32 = self
            .buttons
            .iter()
            .map(|button| caption(&button.label) + BUTTON_PADDING * 2.0 + GAP)
            .sum();
        let chip = (caption(&self.line) + LINE_ROOM + buttons)
            .min(WIDEST)
            .min(maximum_width - MARGIN * 2.0);
        (chip.ceil() + MARGIN * 2.0, HEIGHT + MARGIN * 2.0)
    }

    /// Draw the chip filling its window.
    pub fn draw(
        &mut self,
        context: &mut RenderContext<'_>,
        palette: &Palette,
    ) -> Result<(), RenderError> {
        self.hits.clear();
        let size = context.bar_size();
        let chip = LogicalRect {
            left: MARGIN,
            top: MARGIN,
            right: size.width - MARGIN,
            bottom: MARGIN + HEIGHT,
        };
        let plate = match self.style {
            BarStyle::Premium => Shape::RoundedRect {
                bounds: chip,
                radius: 8.0,
            },
            BarStyle::Console => Shape::Chamfer {
                bounds: chip,
                cut: 4.0,
            },
        };
        context.draw_shadow(
            &[plate],
            Shadow {
                offset: LogicalPoint { x: 0.0, y: 2.0 },
                blur: 8.0,
                color: palette.shadow_key,
            },
        )?;
        context.fill_shape(
            &plate,
            Fill::VerticalGradient {
                top: palette.raised_top,
                bottom: palette.raised_bottom,
            },
        )?;
        let frame = match self.style {
            BarStyle::Premium => palette.stroke_subtle,
            BarStyle::Console => palette.stroke_strong,
        };
        context.outline_shape(&plate, frame)?;
        let center = chip.top + HEIGHT / 2.0;
        let mut right = chip.right - 4.0;
        for index in (0..self.buttons.len()).rev() {
            let width = context
                .measure_text(&self.buttons[index].label, TextStyle::Caption)
                .width
                .ceil()
                + BUTTON_PADDING * 2.0;
            let bounds = LogicalRect {
                left: right - width,
                top: center - BUTTON_HEIGHT / 2.0,
                right,
                bottom: center + BUTTON_HEIGHT / 2.0,
            };
            self.draw_button(context, palette, bounds, index)?;
            right = bounds.left - GAP;
        }
        let line = LogicalRect {
            left: chip.left + 12.0,
            top: center - 8.0,
            right,
            bottom: center + 8.0,
        };
        context.draw_text(
            &self.line,
            TextStyle::Caption,
            line,
            palette.text_primary,
            TextAlignment::Leading,
        )
    }

    fn draw_button(
        &mut self,
        context: &mut RenderContext<'_>,
        palette: &Palette,
        bounds: LogicalRect,
        index: usize,
    ) -> Result<(), RenderError> {
        let accent = self.buttons[index].accent;
        let (fill, ink) = match (accent, self.pressed == Some(index), self.hover == Some(index)) {
            (true, true, _) => (palette.accent_pressed, palette.on_accent),
            (true, false, true) => (palette.accent_hover, palette.on_accent),
            (true, false, false) => (palette.accent, palette.on_accent),
            (false, true, _) => (palette.surface_pressed, palette.text_primary),
            (false, false, true) => (palette.plate_hover, palette.text_primary),
            (false, false, false) => (palette.surface_control, palette.text_primary),
        };
        let shape = match self.style {
            BarStyle::Premium => Shape::RoundedRect { bounds, radius: 6.0 },
            BarStyle::Console => Shape::Rect(bounds),
        };
        context.fill_shape(&shape, Fill::Solid(fill))?;
        context.draw_text(
            &self.buttons[index].label,
            TextStyle::Caption,
            bounds,
            ink,
            TextAlignment::Center,
        )?;
        self.hits.push((bounds, index));
        Ok(())
    }

    /// Fold a pointer event in (chip-window DIPs). Returns whether to draw
    /// again and the button a completed click chose, by its place.
    pub fn on_pointer(&mut self, event: PointerEvent) -> (bool, Option<usize>) {
        let before = (self.hover, self.pressed);
        let mut chosen = None;
        match event {
            PointerEvent::Moved { position } => self.hover = self.hit(position),
            PointerEvent::Exited => {
                self.hover = None;
                self.pressed = None;
            }
            PointerEvent::Pressed { position } => self.pressed = self.hit(position),
            PointerEvent::Released { position } => {
                let hit = self.hit(position);
                if hit.is_some() && hit == self.pressed.take() {
                    chosen = hit;
                }
            }
        }
        ((self.hover, self.pressed) != before, chosen)
    }

    fn hit(&self, position: LogicalPoint) -> Option<usize> {
        self.hits
            .iter()
            .find(|(bounds, _)| bounds.contains(position))
            .map(|(_, index)| *index)
    }
}
