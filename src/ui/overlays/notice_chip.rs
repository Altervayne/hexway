//! A chip that floats by a bar with one line and up to two buttons: the line
//! a new screen's bar says, the countdown of a change that keeps or reverts,
//! the first line a popped-out bar says, Move bar's hint. It never takes the
//! focus; a click on a button is all it answers. It is as wide as its words,
//! up to the widest a chip grows and the width the screen leaves it, and its
//! words wrap past that (`chip_flow`).

// -- Std Imports --
use std::cell::Cell;

// -- Crate Imports --
use crate::config::BarStyle;
use crate::render::theme::Palette;
use crate::render::{
    Error as RenderError, Fill, LogicalPoint, LogicalRect, MeasureContext, RenderContext, Shadow,
    Shape, TextAlignment, TextStyle,
};
use crate::ui::PointerEvent;
use crate::ui::controls::{CHIP_TEXT_LINE, CHIP_WIDEST, ChipFlow, chip_flow};

/// The margin the chip's elevation is drawn in, a button's height and
/// padding, and the gap between parts.
const MARGIN: f32 = 8.0;
const BUTTON_HEIGHT: f32 = 22.0;
const BUTTON_PADDING: f32 = 8.0;
const GAP: f32 = 8.0;
/// The room the chip's line takes before its words, and after its buttons.
const LEAD: f32 = 12.0;
pub(super) const LINE_ROOM: f32 = LEAD + GAP + 4.0;

/// Stands in a line for the count a countdown shows. The chip is sized and
/// wrapped with the widest count, so a second passing moves nothing.
pub const COUNT_MARK: &str = "\u{E000}";
const WIDEST_COUNT: &str = "00";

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
    /// The count said at `COUNT_MARK`.
    count: String,
    buttons: Vec<NoticeButton>,
    style: BarStyle,
    hits: Vec<(LogicalRect, usize)>,
    hover: Option<usize>,
    pressed: Option<usize>,
    /// The widest it may be, as its window was last sized.
    widest: Cell<f32>,
}

impl NoticeChip {
    pub fn new(line: String, buttons: Vec<NoticeButton>, style: BarStyle) -> NoticeChip {
        NoticeChip {
            line,
            count: String::new(),
            buttons,
            style,
            hits: Vec::new(),
            hover: None,
            pressed: None,
            widest: Cell::new(0.0),
        }
    }

    /// Say `line` instead; reports whether it changed.
    pub fn set_line(&mut self, line: String) -> bool {
        std::mem::replace(&mut self.line, line.clone()) != line
    }

    /// Show `seconds` where the line holds `COUNT_MARK`.
    pub fn set_count(&mut self, seconds: u32) {
        self.count = seconds.to_string();
    }

    /// The window's size in DIPs, at most `maximum_width` wide: the chip and
    /// the margin around it.
    pub fn window_size(&self, measure: &MeasureContext<'_>, maximum_width: f32) -> (f32, f32) {
        let widest = CHIP_WIDEST.min(maximum_width - MARGIN * 2.0);
        self.widest.set(widest);
        let flow = self.flow(&|text| measure.measure_text(text, TextStyle::Caption).width, widest);
        (flow.width + MARGIN * 2.0, flow.height + MARGIN * 2.0)
    }

    fn flow(&self, measure: &dyn Fn(&str) -> f32, widest: f32) -> ChipFlow {
        let buttons: f32 = self
            .buttons
            .iter()
            .map(|button| measure(&button.label).ceil() + BUTTON_PADDING * 2.0 + GAP)
            .sum();
        let sized = |text: &str| measure(&text.replace(COUNT_MARK, WIDEST_COUNT));
        let mut flow = chip_flow(&sized, &[&self.line], (LEAD, buttons + LINE_ROOM - LEAD), widest);
        for (_, words) in &mut flow.lines {
            *words = words.replace(COUNT_MARK, &self.count);
        }
        flow
    }

    /// Draw the chip filling its window.
    pub fn draw(
        &mut self,
        context: &mut RenderContext<'_>,
        palette: &Palette,
    ) -> Result<(), RenderError> {
        self.hits.clear();
        let size = context.bar_size();
        let widest = Some(self.widest.get()).filter(|widest| *widest > 0.0).unwrap_or(size.width - MARGIN * 2.0);
        let flow = self.flow(&|text| context.measure_text(text, TextStyle::Caption).width, widest);
        let chip = LogicalRect {
            left: MARGIN,
            top: MARGIN,
            right: size.width - MARGIN,
            bottom: MARGIN + flow.height,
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
        let center = flow.button_center(chip.top);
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
        if flow.stacked {
            right = chip.right - GAP;
        }
        for (index, (_, words)) in flow.lines.iter().enumerate() {
            let top = flow.line_top(chip.top, index);
            let line = LogicalRect { left: chip.left + LEAD, top, right, bottom: top + CHIP_TEXT_LINE };
            context.draw_text(words, TextStyle::Caption, line, palette.text_primary, TextAlignment::Leading)?;
        }
        Ok(())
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

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::{COUNT_MARK, NoticeButton, NoticeChip};
    use crate::config::BarStyle;

    #[test]
    fn a_countdown_keeps_its_size_and_its_line_breaks_every_second() {
        // Digits of unequal widths, the narrowest a "1".
        let measure = |text: &str| text.chars().map(|at| if at == '1' { 3.0 } else { 7.0 }).sum::<f32>();
        let button = |label: &str| NoticeButton { label: label.to_owned(), accent: false };
        let line = format!("Keep Hexway as your taskbar? Windows' comes back in {COUNT_MARK} s.");
        let mut chip = NoticeChip::new(line, vec![button("Keep"), button("Bring back")], BarStyle::Premium);
        for widest in [200.0, 290.0, 380.0, 600.0] {
            let shown: Vec<(f32, f32, Vec<String>)> = (1..=15)
                .map(|seconds: u32| {
                    chip.set_count(seconds);
                    let flow = chip.flow(&measure, widest);
                    assert!(flow.lines.iter().any(|(_, words)| words.contains(&format!("{seconds} s."))));
                    let said = flow.lines.iter().map(|(_, words)| words.replace(&format!("{seconds} s."), "#")).collect();
                    (flow.width, flow.height, said)
                })
                .collect();
            assert!(shown.windows(2).all(|pair| pair[0] == pair[1]), "at {widest}: {shown:?}");
        }
    }
}
