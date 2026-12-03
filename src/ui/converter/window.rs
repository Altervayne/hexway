//! The converter window's body and what it remembers between frames: the
//! model, Keep on top, the last copy, and where each field's text fell. A
//! frame draws the two rows (`fields`), Swap and Copy (`buttons`), the echo
//! line (`echo`) and the key hints (`hints`), and hands back where each
//! control sits and the caret of the field with the focus. The column left
//! of the page holds the category rail (`rail_draw`). An open unit picker
//! (`picker_draw`) is drawn last, over the page, and its controls answer
//! before every other.

// -- Std Imports --
use std::time::{Duration, Instant};

// -- Crate Imports --
use super::model::{ConverterModel, Side};
use super::picker::Picker;
use super::rail::Rail;
use super::rail_rows::Tool;
use super::thumb::ScrollList;
use super::tool_pages::ToolPages;
use crate::config::BarStyle;
use crate::locale::Catalog;
use crate::render::theme::Palette;
use crate::render::{Error as RenderError, GlyphFinish, LogicalRect, LogicalSize, RenderContext, Shape};
use crate::ui::controls::{FieldLayout, FieldShown};
use crate::ui::start::converter_core::{CategoryRef, UnitRef};

/// How long Copy shows the check after a copy.
const COPIED_FOR: Duration = Duration::from_millis(1200);
/// The places of the fields' layouts: the two rows', then the search box's,
/// the density field's and the rows of a Tools page's card.
pub(in crate::ui) const SEARCH_LAYOUT: usize = 2;
pub(in crate::ui) const DPI_LAYOUT: usize = 3;
pub(in crate::ui) const ROW_LAYOUT: usize = 4;
const LAYOUTS: usize = ROW_LAYOUT + 6;

/// A control of the converter window.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(in crate::ui) enum ConverterTarget {
    /// Keep on top, in the title bar.
    Pin,
    Field(Side),
    Unit(Side),
    Swap,
    Copy,
    /// The rail's search box, and its button that empties it.
    Search,
    SearchClear,
    /// The rail as one stop of the keyboard, on the kind shown.
    Rail,
    /// A kind's row in the rail.
    Category(CategoryRef),
    /// A hit of the search, by its place among them.
    Hit(usize),
    /// A unit's line in the open picker, and the sheet around the lines,
    /// which takes a press so nothing under it does.
    Picker(UnitRef),
    PickerSheet,
    /// A page of the rail's Tools group.
    Tool(Tool),
    /// A row of a Tools page's card, by its place in it, and the button
    /// that copies its code.
    Row(usize),
    RowCopy(usize),
    /// The pixel density field.
    Dpi,
    /// An option of the Number bases page's mode choice and of its width
    /// choice, by its place in the list.
    Mode(usize),
    Width(usize),
    /// The two choices as stops of the keyboard, on the option chosen.
    ModeChoice,
    WidthChoice,
    /// The scroll thumb of a list, and the track beside it.
    Thumb(ScrollList),
    Track(ScrollList),
}

/// What the converter window holds between frames.
#[derive(Clone, Debug)]
pub(in crate::ui) struct ConverterState {
    pub(in crate::ui) model: ConverterModel,
    pub(in crate::ui) rail: Rail,
    /// The unit picker, while one is open.
    pub(in crate::ui) picker: Option<Picker>,
    /// A list moved under a pointer that did not: what the pointer rests on
    /// is read again at the next frame.
    pub(in crate::ui) hover_stale: bool,
    pub(in crate::ui) pinned: bool,
    /// How far below its top the held thumb was taken.
    pub(in crate::ui) thumb_grab: f32,
    /// The Tools pages, and which one shows in place of the unit page.
    pub(in crate::ui) tools: ToolPages,
    /// When the result was last copied, and which row of a Tools page's card
    /// it was copied from.
    pub(in crate::ui) copied_at: Option<Instant>,
    pub(in crate::ui) copied_row: Option<usize>,
    /// Where each field's text fell at the last frame, for the pointer, at
    /// the places named above.
    pub(in crate::ui) layouts: [Option<FieldLayout>; LAYOUTS],
}

impl ConverterState {
    pub(in crate::ui) fn new(model: ConverterModel) -> ConverterState {
        ConverterState {
            model,
            rail: Rail::new(),
            picker: None,
            hover_stale: false,
            pinned: false,
            thumb_grab: 0.0,
            tools: ToolPages::default(),
            copied_at: None,
            copied_row: None,
            layouts: Default::default(),
        }
    }

    /// Where the text at place `at` of the layouts fell at the last frame:
    /// `Side::index` for the two rows', then `SEARCH_LAYOUT`, `DPI_LAYOUT`
    /// and `ROW_LAYOUT` and after.
    pub(in crate::ui) fn layout_at(&self, at: usize) -> Option<&FieldLayout> {
        self.layouts.get(at)?.as_ref()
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
            self.copied_row = None;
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
    /// The letters the picker's jump chip shows.
    pub(in crate::ui) chip: Option<&'a str>,
    /// How far the field typed in was slid at the last frame.
    pub(in crate::ui) scroll: f32,
    pub(in crate::ui) size: LogicalSize,
}

/// What a frame drew: where each control sits, the caret of the field with
/// the focus, where each field's text fell, and where the rail's list and the
/// picker's were scrolled to and how far they go.
#[derive(Debug, Default)]
pub(in crate::ui) struct Drawn {
    pub(in crate::ui) hits: Vec<(LogicalRect, ConverterTarget)>,
    pub(in crate::ui) caret: Option<FieldShown>,
    pub(in crate::ui) layouts: [Option<FieldLayout>; LAYOUTS],
    pub(in crate::ui) rail: (f32, f32),
    pub(in crate::ui) picker: (f32, f32, f32),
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
    super::rail_draw::draw_rail(context, scene, &mut drawn)?;
    match scene.state.tools.shown() {
        Some(Tool::Colour) => super::colour_page::draw_colour_page(context, scene, &mut drawn)?,
        Some(Tool::Bases) => super::bases_page::draw_bases_page(context, scene, &mut drawn)?,
        None => {
            for side in [Side::From, Side::To] {
                super::fields::draw_row(context, scene, side, &mut drawn)?;
            }
            super::buttons::draw_swap(context, scene, &mut drawn)?;
            super::echo::draw_echo(context, scene)?;
            super::dpi_field::draw_dpi_field(context, scene, &mut drawn)?;
            super::buttons::draw_copy(context, scene, &mut drawn)?;
        }
    }
    super::hints::draw_hints(context, scene)?;
    if let Some(picker) = scene.state.picker.as_ref() {
        super::picker_draw::draw_picker(context, scene, picker, &mut drawn)?;
    }
    Ok(drawn)
}
