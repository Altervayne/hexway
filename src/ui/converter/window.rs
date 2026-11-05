//! The converter window's body and what it remembers between frames: the
//! model, Keep on top, the last copy, and where each field's text fell. A
//! frame draws the two rows (`fields`), Swap and Copy (`buttons`), the echo
//! line (`echo`) and the key hints (`hints`), and hands back where each
//! control sits and the caret of the field with the focus. The column left
//! of the page, the category rail's, is drawn empty.

// -- Std Imports --
use std::time::{Duration, Instant};

// -- Crate Imports --
use super::model::{ConverterModel, Side};
use crate::config::BarStyle;
use crate::locale::Catalog;
use crate::render::theme::Palette;
use crate::render::{Error as RenderError, GlyphFinish, LogicalRect, LogicalSize, RenderContext, Shape};
use crate::ui::controls::{FieldLayout, FieldShown};

/// How long Copy shows the check after a copy.
const COPIED_FOR: Duration = Duration::from_millis(1200);

/// A control of the converter window.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(in crate::ui) enum ConverterTarget {
    /// Keep on top, in the title bar.
    Pin,
    Field(Side),
    Unit(Side),
    Swap,
    Copy,
}

/// What the converter window holds between frames.
#[derive(Clone, Debug)]
pub(in crate::ui) struct ConverterState {
    pub(in crate::ui) model: ConverterModel,
    pub(in crate::ui) pinned: bool,
    /// When the result was last copied.
    pub(in crate::ui) copied_at: Option<Instant>,
    /// Where each field's text fell at the last frame, for the pointer.
    pub(in crate::ui) layouts: [Option<FieldLayout>; 2],
}

impl ConverterState {
    pub(in crate::ui) fn new(model: ConverterModel) -> ConverterState {
        ConverterState { model, pinned: false, copied_at: None, layouts: Default::default() }
    }

    /// Where `side`'s text fell at the last frame.
    pub(in crate::ui) fn layout(&self, side: Side) -> Option<&FieldLayout> {
        self.layouts[side.index()].as_ref()
    }

    /// Whether Copy shows the check at `now`.
    pub(in crate::ui) fn shows_copied(&self, now: Instant) -> bool {
        self.copied_at.is_some_and(|at| now.saturating_duration_since(at) < COPIED_FOR)
    }

    /// Let go of a check whose time is up at `now`: `None` when there was
    /// none, else whether it still shows.
    pub(in crate::ui) fn settle_copied(&mut self, now: Instant) -> Option<bool> {
        self.copied_at?;
        let shows = self.shows_copied(now);
        if !shows {
            self.copied_at = None;
        }
        Some(shows)
    }
}

/// Everything one frame of the body reads.
pub(in crate::ui) struct Scene<'a> {
    pub(in crate::ui) state: &'a ConverterState,
    pub(in crate::ui) catalog: &'a Catalog,
    pub(in crate::ui) palette: &'a Palette,
    pub(in crate::ui) style: BarStyle,
    pub(in crate::ui) hover: Option<ConverterTarget>,
    pub(in crate::ui) pressed: Option<ConverterTarget>,
    pub(in crate::ui) focus: Option<ConverterTarget>,
    pub(in crate::ui) focus_visible: bool,
    /// Copy shows the check.
    pub(in crate::ui) copied: bool,
    /// How far the field typed in was slid at the last frame.
    pub(in crate::ui) scroll: f32,
    pub(in crate::ui) size: LogicalSize,
}

/// What a frame drew: where each control sits, the caret of the field with
/// the focus, and where each field's text fell.
#[derive(Debug, Default)]
pub(in crate::ui) struct Drawn {
    pub(in crate::ui) hits: Vec<(LogicalRect, ConverterTarget)>,
    pub(in crate::ui) caret: Option<FieldShown>,
    pub(in crate::ui) layouts: [Option<FieldLayout>; 2],
}

impl Scene<'_> {
    /// The corner of a field or a button.
    pub(super) fn radius(&self) -> f32 {
        if self.style == BarStyle::Console { 0.0 } else { super::page::PREMIUM_RADIUS }
    }

    pub(super) fn shape(&self, bounds: LogicalRect) -> Shape {
        match self.style {
            BarStyle::Premium => Shape::RoundedRect { bounds, radius: self.radius() },
            BarStyle::Console => Shape::Rect(bounds),
        }
    }

    pub(super) fn finish(&self) -> GlyphFinish {
        if self.style == BarStyle::Console { GlyphFinish::Square } else { GlyphFinish::Round }
    }

    /// Whether `target` is under the pointer, and whether it is pressed.
    pub(super) fn is_hot(&self, target: ConverterTarget) -> (bool, bool) {
        (self.hover == Some(target), self.pressed == Some(target))
    }

    /// Whether `target` draws the focus ring.
    pub(super) fn shows_focus(&self, target: ConverterTarget) -> bool {
        self.focus_visible && self.focus == Some(target)
    }
}

/// Draw the body of the window, under its title bar.
pub(in crate::ui) fn draw_converter_body(context: &mut RenderContext<'_>, scene: &Scene<'_>) -> Result<Drawn, RenderError> {
    let mut drawn = Drawn::default();
    for side in [Side::From, Side::To] {
        super::fields::draw_row(context, scene, side, &mut drawn)?;
    }
    super::buttons::draw_swap(context, scene, &mut drawn)?;
    super::echo::draw_echo(context, scene)?;
    super::buttons::draw_copy(context, scene, &mut drawn)?;
    super::hints::draw_hints(context, scene)?;
    Ok(drawn)
}
