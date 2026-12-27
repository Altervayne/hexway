//! The update's card, at the end of the bar as Hexsnap's chip: the way from
//! one version to the next, what it brings or what goes on, and its buttons.
//! One size for every state, so no button moves. Its window takes clicks and
//! never the keyboard; what a click chose comes back as an `UpdateAct`.

// -- Crate Imports --
use super::card_road::{ROAD_HEIGHT, draw_road};
use super::card_words::{CardBody, CardButton, CardFace};
use super::clicks::Clicks;
use super::facts::UpdateAct;
use crate::config::BarStyle;
use crate::render::theme::Palette;
use crate::render::{
    Error as RenderError, Fill, LogicalPoint, LogicalRect, LogicalSize, RenderContext, Shadow, Shape, TextAlignment,
    TextStyle,
};
use crate::ui::PointerEvent;
use crate::ui::controls::{BUTTON_HEIGHT, ButtonKind, button_width, draw_button, wrap};

/// The margin round the plate its elevation is drawn in, the plate, its
/// padding, the body's place under the way, its lines and the bullets' indent.
pub(super) const MARGIN: f32 = 8.0;
const PLATE: (f32, f32) = (380.0, 188.0);
const PADDING: f32 = 16.0;
const BODY_GAP: f32 = 12.0;
const LINE: f32 = 20.0;
const INDENT: f32 = 14.0;
const BUTTON_GAP: f32 = 8.0;

/// The card's window, its margin included.
pub const UPDATE_CARD_SIZE: LogicalSize = LogicalSize { width: PLATE.0 + MARGIN * 2.0, height: PLATE.1 + MARGIN * 2.0 };

/// A plate of the update's small surfaces at `bounds`: as Hexsnap's chip,
/// Console's cut `cut` deep with a stronger outline.
pub(super) fn draw_plate(
    context: &mut RenderContext<'_>,
    (palette, style): (&Palette, BarStyle),
    bounds: LogicalRect,
    cut: f32,
) -> Result<(), RenderError> {
    let (plate, outline) = match style {
        BarStyle::Premium => (Shape::RoundedRect { bounds, radius: 8.0 }, palette.stroke_subtle),
        BarStyle::Console => (Shape::Chamfer { bounds, cut }, palette.stroke_strong),
    };
    let shadow = Shadow { offset: LogicalPoint { x: 0.0, y: 2.0 }, blur: MARGIN, color: palette.shadow_key };
    context.draw_shadow(&[plate], shadow)?;
    context.fill_shape(&plate, Fill::VerticalGradient { top: palette.raised_top, bottom: palette.raised_bottom })?;
    context.outline_shape(&plate, outline)
}

/// The card's pointer state and where its buttons were drawn.
#[derive(Debug, Default)]
pub struct UpdateCard {
    clicks: Clicks,
}

impl UpdateCard {
    /// Draw `face` filling the window.
    pub fn draw(
        &mut self,
        context: &mut RenderContext<'_>,
        (palette, style): (&Palette, BarStyle),
        face: &CardFace,
    ) -> Result<(), RenderError> {
        self.clicks.clear();
        let size = context.bar_size();
        let plate = LogicalRect { left: MARGIN, top: MARGIN, right: size.width - MARGIN, bottom: size.height - MARGIN };
        draw_plate(context, (palette, style), plate, 8.0)?;
        let inner = LogicalRect {
            left: plate.left + PADDING,
            top: plate.top + PADDING,
            right: plate.right - PADDING,
            bottom: plate.bottom - PADDING,
        };
        let way = LogicalRect { bottom: inner.top + ROAD_HEIGHT, ..inner };
        draw_road(context, (palette, style), (&face.versions.0, &face.versions.1), face.road, way)?;
        let body = LogicalRect { top: way.bottom + BODY_GAP, bottom: way.bottom + BODY_GAP + LINE * 3.0, ..inner };
        draw_body(context, (palette, style), face, body)?;
        self.draw_foot(context, (palette, style), face, LogicalRect { top: inner.bottom - BUTTON_HEIGHT, ..inner })
    }

    fn draw_foot(
        &mut self,
        context: &mut RenderContext<'_>,
        look: (&Palette, BarStyle),
        face: &CardFace,
        foot: LogicalRect,
    ) -> Result<(), RenderError> {
        if let Some(count) = &face.count {
            let line = LogicalRect { top: foot.top + 6.0, bottom: foot.top + 22.0, ..foot };
            context.draw_text(count, TextStyle::Caption, line, look.0.text_secondary, TextAlignment::Leading)?;
        }
        if let Some(button) = &face.left {
            let bounds = LogicalRect { right: foot.left + button_width(context, &button.label, false), ..foot };
            self.draw_one(context, look, button, bounds)?;
        }
        let mut right = foot.right;
        for button in face.right.iter().rev() {
            let bounds = LogicalRect { left: right - button_width(context, &button.label, false), right, ..foot };
            self.draw_one(context, look, button, bounds)?;
            right = bounds.left - BUTTON_GAP;
        }
        Ok(())
    }

    fn draw_one(
        &mut self,
        context: &mut RenderContext<'_>,
        (palette, style): (&Palette, BarStyle),
        button: &CardButton,
        bounds: LogicalRect,
    ) -> Result<(), RenderError> {
        let state = self.clicks.note(bounds, button.act);
        let kind = if button.accent { ButtonKind::Accent } else { ButtonKind::Plain };
        draw_button(context, palette, style, bounds, &button.label, kind, state)
    }

    /// A pointer event in the window's DIPs: whether to draw again, and what a
    /// click chose.
    pub fn on_pointer(&mut self, event: PointerEvent) -> (bool, Option<UpdateAct>) {
        self.clicks.on_pointer(event)
    }

    /// Whether the pointer is on the card.
    pub fn hovered(&self) -> bool {
        self.clicks.hovered()
    }

    /// The pointer left with the card, which went.
    pub fn let_go(&mut self) {
        self.clicks.let_go();
    }
}

fn draw_body(
    context: &mut RenderContext<'_>,
    (palette, style): (&Palette, BarStyle),
    face: &CardFace,
    body: LogicalRect,
) -> Result<(), RenderError> {
    let line = |index: usize| LogicalRect {
        top: body.top + LINE * index as f32,
        bottom: body.top + LINE * (index + 1) as f32,
        ..body
    };
    match &face.body {
        CardBody::News { bullets, metered } => {
            // With no news to list, the card still says what it is about.
            if bullets.is_empty() {
                context.draw_text(&face.title, TextStyle::BodyStrong, line(0), palette.text_primary, TextAlignment::Leading)?;
            }
            for (index, bullet) in bullets.iter().enumerate() {
                draw_dot(context, (palette, style), LogicalPoint { x: body.left + 2.0, y: line(index).top + 8.0 })?;
                let words = LogicalRect { left: body.left + INDENT, ..line(index) };
                context.draw_text(bullet, TextStyle::Body, words, palette.text_primary, TextAlignment::Leading)?;
            }
            if let Some(metered) = metered {
                context.draw_text(metered, TextStyle::Body, line(2), palette.text_secondary, TextAlignment::Leading)?;
            }
        }
        CardBody::Text(text) => {
            context.draw_text(&face.title, TextStyle::BodyStrong, line(0), palette.text_primary, TextAlignment::Leading)?;
            let room = body.right - body.left;
            let lines = wrap(&|text| context.measure_text(text, TextStyle::Body).width, text, room);
            for (index, words) in lines.iter().take(2).enumerate() {
                context.draw_text(words, TextStyle::Body, line(index + 1), palette.text_secondary, TextAlignment::Leading)?;
            }
        }
    }
    Ok(())
}

/// A bullet's dot, its top left corner at `at`: a square in Console.
pub(super) fn draw_dot(
    context: &mut RenderContext<'_>,
    (palette, style): (&Palette, BarStyle),
    at: LogicalPoint,
) -> Result<(), RenderError> {
    let bounds = LogicalRect { left: at.x, top: at.y, right: at.x + 4.0, bottom: at.y + 4.0 };
    let dot = match style {
        BarStyle::Premium => Shape::RoundedRect { bounds, radius: 2.0 },
        BarStyle::Console => Shape::Rect(bounds),
    };
    context.fill_shape(&dot, Fill::Solid(palette.text_tertiary))
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::{BUTTON_GAP, PADDING, PLATE};
    use crate::locale::{Catalog, offered_languages};
    use crate::render::{RenderDevice, TextStyle};
    use crate::ui::controls::wrap;
    use crate::ui::update::card_words::{CardBody, CardFace, card_face};
    use crate::ui::update::sample_tests::{every_card, offered};

    const ROOM: f32 = PLATE.0 - PADDING * 2.0;

    fn faces(catalog: &'static Catalog) -> Vec<CardFace> {
        every_card().into_iter().map(|(_, shown)| card_face(&offered(), shown, catalog).expect("an offer")).collect()
    }

    #[test]
    fn every_state_fits_the_one_size_in_every_language() {
        let device = RenderDevice::new().expect("a render device");
        let core = device.text_core().measure_context();
        let width = |text: &str, style| core.measure_text(text, style).width.ceil();
        for tag in offered_languages() {
            for face in faces(Catalog::bundled(tag).expect("bundled")) {
                assert!(width(&face.title, TextStyle::BodyStrong) <= ROOM, "{tag}: {}", face.title);
                match &face.body {
                    CardBody::Text(text) => {
                        let lines = wrap(&|text| width(text, TextStyle::Body), text, ROOM);
                        assert!(lines.len() <= 2, "{tag}: {lines:?}");
                    }
                    CardBody::News { metered, .. } => {
                        let line = metered.as_deref().unwrap_or_default();
                        assert!(width(line, TextStyle::Body) <= ROOM, "{tag}: {line}");
                    }
                }
                let buttons = face.left.iter().chain(&face.right).map(|button| width(&button.label, TextStyle::CaptionStrong) + 24.0 + BUTTON_GAP);
                let count = face.count.as_deref().map_or(0.0, |count| width(count, TextStyle::Caption) + BUTTON_GAP);
                assert!(buttons.sum::<f32>() + count - BUTTON_GAP <= ROOM, "{tag}: the buttons of {}", face.title);
            }
        }
    }

    #[test]
    fn the_card_names_what_it_is_about() {
        let titles: Vec<String> = faces(Catalog::english()).into_iter().map(|face| face.title).collect();
        assert_eq!(titles[0], "Hexway 1.4.1 is available");
        assert!(titles.iter().all(|title| title.contains("Hexway 1.4.1")), "{titles:?}");
    }
}
