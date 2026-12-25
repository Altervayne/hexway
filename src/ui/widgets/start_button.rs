//! The Start button: the logo, alone when compact, or leading a search field
//! with a "Search" placeholder. A docked field sits in a framed box inside the
//! element; on islands the island itself is the field. While Start it opened
//! is up the placeholder gives way, so only one search box is on screen. A
//! click opens Start, which the application anchors to this button. A count on
//! the logo says how many windows want attention with no button on any bar.

// -- Std Imports --
use std::cell::{Cell, RefCell};
use std::rc::Rc;

// -- Crate Imports --
use crate::config::DockEdge;
use crate::locale::TextKey;
use crate::render::theme::Palette;
use crate::render::{
    Error as RenderError, Fill, LogicalPoint, LogicalRect, RenderContext, Shape, TextAlignment,
    TextStyle,
};
use crate::ui::bar::{WidgetFrame, dock_logo_side};
use super::start_picture::{StartPicture, draw_start_picture};
use crate::ui::glyphs::{LOGO_SIDE, LogoState, draw_start_logo, logo_slot_width};
use crate::ui::widget::{Widget, WidgetAction};

/// The placeholder in the field.
const PLACEHOLDER: TextKey = TextKey::new("start_button.search");
/// Where the logo starts in a field: inside a docked frame, and clear of an
/// island's hexagon point.
const DOCKED_FIELD_PADDING: f32 = 8.0;
const ISLAND_FIELD_PADDING: f32 = 14.0;
/// The gap after the logo, and the docked frame's inset in the element.
const FIELD_GAP: f32 = 8.0;
const FRAME_INSET: f32 = 4.0;
/// The placeholder's line box.
const PLACEHOLDER_HEIGHT: f32 = 20.0;

/// The docked field's framed box in a Start element of `bounds`: inset on
/// every side, so the hover veil over the element frames it evenly.
pub(in crate::ui) fn field_frame(bounds: LogicalRect) -> LogicalRect {
    LogicalRect {
        left: bounds.left + FRAME_INSET,
        top: bounds.top + FRAME_INSET,
        right: bounds.right - FRAME_INSET,
        bottom: bounds.bottom - FRAME_INSET,
    }
}

/// Where the logo's centre sits in a Start element.
pub(in crate::ui) fn logo_center(
    bounds: LogicalRect,
    compact: bool,
    islands: bool,
) -> LogicalPoint {
    let middle_y = bounds.top + bounds.height() / 2.0;
    if compact {
        return LogicalPoint {
            x: bounds.left + bounds.width() / 2.0,
            y: middle_y,
        };
    }
    let padding = if islands {
        ISLAND_FIELD_PADDING
    } else {
        FRAME_INSET + DOCKED_FIELD_PADDING
    };
    LogicalPoint {
        x: bounds.left + padding + logo_slot_width() / 2.0,
        y: middle_y,
    }
}

// ################
// # Start button #
// ################

pub(in crate::ui) struct StartButton {
    /// Windows that want attention with no button on any bar.
    attention: Rc<Cell<usize>>,
    /// The person's own picture in place of the logo.
    picture: Rc<RefCell<Option<StartPicture>>>,
    /// The state of the machine the logo carries; a picture carries none.
    logo: Rc<Cell<LogoState>>,
}

impl StartButton {
    pub(in crate::ui) fn new(
        attention: Rc<Cell<usize>>,
        picture: Rc<RefCell<Option<StartPicture>>>,
        logo: Rc<Cell<LogoState>>,
    ) -> StartButton {
        StartButton { attention, picture, logo }
    }
}

impl Widget for StartButton {
    fn is_interactive(&self) -> bool {
        true
    }

    fn draw(
        &self,
        context: &mut RenderContext<'_>,
        frame: &WidgetFrame<'_>,
    ) -> Result<(), RenderError> {
        let spec = frame.look.spec;
        let palette = frame.look.palette;
        let bounds = frame.bounds;
        let center = logo_center(bounds, frame.compact, spec.is_islands());

        if !frame.compact && !spec.is_islands() {
            let field = field_frame(bounds);
            let shape = if spec.is_console() {
                Shape::Chamfer {
                    bounds: field,
                    cut: 4.0,
                }
            } else {
                Shape::RoundedRect {
                    bounds: field,
                    radius: 8.0,
                }
            };
            context.fill_shape(&shape, Fill::Solid(frame.look.field_plate()))?;
            context.outline_shape(&shape, palette.stroke_subtle)?;
        }
        let pictured = match self.picture.borrow().as_ref() {
            Some(picture) => draw_start_picture(
                context,
                (spec, palette),
                picture,
                ((bounds, frame.grown), frame.compact, frame.state.open),
                center,
            )?,
            None => false,
        };
        if !pictured {
            // On the dock the plate behind the tile says Start is open.
            let (side, open) = if spec.is_dock() { (dock_logo_side(bounds), false) } else { (LOGO_SIDE, frame.state.open) };
            draw_start_logo(context, (center, side), (open, self.logo.get()), palette)?;
        }
        draw_attention_count(
            context,
            self.attention.get(),
            center,
            bounds,
            spec.edge,
            palette,
        )?;

        if frame.compact || frame.state.open {
            return Ok(());
        }
        let text_left = center.x + logo_slot_width() / 2.0 + FIELD_GAP;
        let field_right = if spec.is_islands() { bounds.right } else { field_frame(bounds).right };
        let placeholder = LogicalRect {
            left: text_left,
            top: center.y - PLACEHOLDER_HEIGHT / 2.0,
            right: field_right - DOCKED_FIELD_PADDING,
            bottom: center.y + PLACEHOLDER_HEIGHT / 2.0,
        };
        context.draw_text(
            frame.look.catalog.text(PLACEHOLDER),
            TextStyle::Body,
            placeholder,
            palette.text_tertiary,
            TextAlignment::Leading,
        )
    }

    fn on_click(&self) -> WidgetAction {
        WidgetAction::OpenStart
    }
}

/// The attention count on the logo: an accent pill 16 tall over a ring of the
/// surface, on the logo's far side toward the end of the bar, kept 1 DIP
/// inside the element so its clip never cuts it. "99+" caps it.
fn draw_attention_count(
    context: &mut RenderContext<'_>,
    count: usize,
    center: LogicalPoint,
    bounds: LogicalRect,
    edge: DockEdge,
    palette: &Palette,
) -> Result<(), RenderError> {
    if count == 0 {
        return Ok(());
    }
    let text = if count > 99 {
        "99+".to_owned()
    } else {
        count.to_string()
    };
    let width = (context.measure_text(&text, TextStyle::Label).width + 8.0)
        .ceil()
        .max(16.0);
    let (along, across) = (10.0, -10.0);
    let (x, y) = match edge {
        DockEdge::Bottom => (center.x + along, center.y + across),
        DockEdge::Top => (center.x + along, center.y - across),
        DockEdge::Left => (center.x - across, center.y + along),
        DockEdge::Right => (center.x + across, center.y + along),
    };
    let left = (x - width / 2.0).clamp(
        bounds.left + 2.0,
        (bounds.right - 2.0 - width).max(bounds.left),
    );
    let top = (y - 8.0).clamp(bounds.top + 2.0, (bounds.bottom - 18.0).max(bounds.top));
    let pill = LogicalRect {
        left,
        top,
        right: left + width,
        bottom: top + 16.0,
    };
    let ring = LogicalRect {
        left: pill.left - 1.0,
        top: pill.top - 1.0,
        right: pill.right + 1.0,
        bottom: pill.bottom + 1.0,
    };
    context.fill_shape(
        &Shape::RoundedRect {
            bounds: ring,
            radius: 9.0,
        },
        Fill::Solid(palette.surface_base),
    )?;
    context.fill_shape(
        &Shape::RoundedRect {
            bounds: pill,
            radius: 8.0,
        },
        Fill::Solid(palette.accent),
    )?;
    context.draw_text(
        &text,
        TextStyle::Label,
        pill,
        palette.on_accent,
        TextAlignment::Center,
    )
}
