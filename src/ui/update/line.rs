//! The line after an update: which Hexway runs now, a button for what is new
//! and a close. It shows once, at the end of the bar where the card was.

// -- Crate Imports --
use super::card::{MARGIN, draw_plate};
use super::clicks::Clicks;
use super::facts::UpdateAct;
use super::words::WHAT_IS_NEW;
use crate::config::{BarStyle, UpdateVersion};
use crate::locale::{Catalog, TemplateKey};
use crate::render::theme::Palette;
use crate::render::{
    Error as RenderError, Fill, GlyphFinish, LogicalRect, LogicalSize, MeasureContext, RenderContext, Shape,
    TextAlignment, TextStyle,
};
use crate::ui::PointerEvent;
use crate::ui::controls::{ButtonKind, ButtonState, SMALL_BUTTON_HEIGHT, centred_box, draw_button};
use crate::ui::glyphs::draw_logo;
use crate::ui::glyphs::glyph_edit::CLOSE;

const NOW: TemplateKey<1> = TemplateKey::new("update.line.now", ["version"]);

/// The plate's height, its paddings, the gap between its parts, the one more
/// before the button, its logo and its close.
const HEIGHT: f32 = 36.0;
const PADDING: (f32, f32) = (12.0, 8.0);
const GAP: f32 = 10.0;
const BUTTON_MORE: f32 = 4.0;
const LOGO: f32 = 20.0;
const CLOSE_SIDE: f32 = 20.0;

/// What the line says of `running`, its window's name too.
pub fn line_words(running: UpdateVersion, catalog: &Catalog) -> String {
    catalog.fill(NOW, [&running.to_string()])
}

fn button_room(measure: &MeasureContext<'_>, catalog: &Catalog) -> f32 {
    (measure.measure_text(catalog.text(WHAT_IS_NEW), TextStyle::Caption).width + 16.0).ceil()
}

/// The line's window for `words`, its margin included.
pub fn update_line_size(measure: &MeasureContext<'_>, words: &str, catalog: &Catalog) -> LogicalSize {
    let text = measure.measure_text(words, TextStyle::Body).width.ceil() + 1.0;
    let parts = LOGO + text + BUTTON_MORE + button_room(measure, catalog) + CLOSE_SIDE + GAP * 3.0;
    LogicalSize { width: PADDING.0 + parts + PADDING.1 + MARGIN * 2.0, height: HEIGHT + MARGIN * 2.0 }
}

/// The line's pointer state and where its buttons were drawn.
#[derive(Debug, Default)]
pub struct UpdateLine {
    clicks: Clicks,
}

impl UpdateLine {
    /// Draw `words` filling the window.
    pub fn draw(
        &mut self,
        context: &mut RenderContext<'_>,
        (palette, style): (&Palette, BarStyle),
        words: &str,
        catalog: &Catalog,
    ) -> Result<(), RenderError> {
        self.clicks.clear();
        let size = context.bar_size();
        let plate = LogicalRect { left: MARGIN, top: MARGIN, right: size.width - MARGIN, bottom: size.height - MARGIN };
        draw_plate(context, (palette, style), plate, 4.0)?;
        let middle = (plate.top + plate.bottom) / 2.0;
        let across = |left: f32, right: f32, height: f32| LogicalRect {
            left,
            top: middle - height / 2.0,
            right,
            bottom: middle + height / 2.0,
        };
        let logo = across(plate.left + PADDING.0, plate.left + PADDING.0 + LOGO, LOGO);
        draw_logo(context, logo, &palette.logo, 1.0)?;
        let close = across(plate.right - PADDING.1 - CLOSE_SIDE, plate.right - PADDING.1, CLOSE_SIDE);
        let label = catalog.text(WHAT_IS_NEW);
        let width = (context.measure_text(label, TextStyle::Caption).width + 16.0).ceil();
        let button = across(close.left - GAP - width, close.left - GAP, SMALL_BUTTON_HEIGHT);
        let text = across(logo.right + GAP, button.left - GAP - BUTTON_MORE, 20.0);
        context.draw_text(words, TextStyle::Body, text, palette.text_primary, TextAlignment::Leading)?;
        let state = ButtonState { small: true, ..self.clicks.note(button, UpdateAct::WhatIsNew) };
        draw_button(context, palette, style, button, label, ButtonKind::Plain, state)?;
        if self.clicks.note(close, UpdateAct::CloseLine).hovered {
            let lit = match style {
                BarStyle::Premium => Shape::RoundedRect { bounds: close, radius: 4.0 },
                BarStyle::Console => Shape::Rect(close),
            };
            context.fill_shape(&lit, Fill::Solid(palette.surface_control))?;
        }
        let finish = if style == BarStyle::Premium { GlyphFinish::Round } else { GlyphFinish::Square };
        context.stroke_glyph(&CLOSE, centred_box(close, 10.0), palette.text_secondary, finish)
    }

    /// A pointer event in the window's DIPs: whether to draw again, and what a
    /// click chose.
    pub fn on_pointer(&mut self, event: PointerEvent) -> (bool, Option<UpdateAct>) {
        self.clicks.on_pointer(event)
    }

    /// Whether the pointer is on the line, which stays while it is.
    pub fn hovered(&self) -> bool {
        self.clicks.hovered()
    }

    /// The pointer left with the line, which went.
    pub fn let_go(&mut self) {
        self.clicks.let_go();
    }
}
