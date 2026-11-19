//! Drawing the history window's body, under its title bar: the rail
//! (`draw_rail`), the strip (`draw_strip`), and the list: a header for each
//! day group, then the rows as the bar panel draws them or the cells of a
//! grid (`draw_grid`), the scroll thumb, the foot of a cut list, or the words
//! of an empty one (`draw_empty`). Over those come the detail sheet
//! (`draw_sheet`), the foot's toast (`draw_toast`) and the context menu
//! (`draw_menu`), whose controls answer before everything under them. A
//! frame hands back where every control
//! sits, the caret of the search with the focus, and the keys of the rows it
//! drew.

// -- Std Imports --
use std::time::Instant;

// -- Crate Imports --
use super::draw_colours::{draw_colour_header, draw_colour_row};
use super::draw_dock::draw_dock;
use super::draw_empty::draw_empty;
use super::draw_grid::{draw_cells, draw_check_badge};
use super::draw_menu::draw_menu;
use super::draw_rail::draw_rail;
use super::draw_sheet::draw_sheet;
use super::draw_strip::draw_strip;
use super::draw_toast::draw_toast;
use super::layout::{Frame, HEADER, Line, rect};
use super::model::DayGroup;
use super::state::HistoryWindowState;
use super::WindowTarget;
use crate::config::BarStyle;
use crate::locale::{Catalog, TextKey};
use crate::render::theme::Palette;
use crate::render::{
    Error as RenderError, Fill, GlyphFinish, LogicalRect, LogicalSize, RenderContext, Shape, TextAlignment, TextStyle,
};
use crate::ui::controls::{FieldLayout, FieldShown, control_plate};
use crate::ui::copy::{
    HISTORY_DAY_EARLIER, HISTORY_DAY_TODAY, HISTORY_DAY_WEEK, HISTORY_DAY_YESTERDAY, HISTORY_LATEST, console_upper,
};
use crate::ui::status::{RowBoxes, RowLook, draw_history_row, short_date};

/// A header's text starts this far in, and its words keep this far from the
/// date and from the rule that follows.
pub(super) const HEADER_LEFT: f32 = 16.0;
pub(super) const HEADER_GAP: f32 = 10.0;
/// The bar at the left of a selected row.
pub(super) const SELECTED_BAR: f32 = 16.0;

/// Everything one frame of the body reads.
pub(in crate::ui) struct Scene<'a> {
    pub(in crate::ui) state: &'a HistoryWindowState,
    pub(in crate::ui) catalog: &'a Catalog,
    pub(in crate::ui) palette: &'a Palette,
    pub(in crate::ui) style: BarStyle,
    pub(in crate::ui) hover: Option<WindowTarget>,
    pub(in crate::ui) pressed: Option<WindowTarget>,
    pub(in crate::ui) focus: Option<WindowTarget>,
    pub(in crate::ui) focus_visible: bool,
    /// How far the search's text was slid at the last frame.
    pub(in crate::ui) text_scroll: f32,
    pub(in crate::ui) size: LogicalSize,
    /// The title bar's height, which the body sits under.
    pub(in crate::ui) title: f32,
    pub(in crate::ui) now: Instant,
}

/// What a frame drew: where each control sits, the caret of the search
/// while it has the focus, where its text fell, and the keys of the rows.
#[derive(Debug, Default)]
pub(in crate::ui) struct Drawn {
    pub(in crate::ui) hits: Vec<(LogicalRect, WindowTarget)>,
    pub(in crate::ui) caret: Option<FieldShown>,
    pub(in crate::ui) search_layout: Option<FieldLayout>,
    pub(in crate::ui) on_screen: Vec<u64>,
}

impl Scene<'_> {
    /// The corner of a plate.
    pub(super) fn shape(&self, bounds: LogicalRect) -> Shape {
        match self.style {
            BarStyle::Premium => Shape::RoundedRect { bounds, radius: 6.0 },
            BarStyle::Console => Shape::Rect(bounds),
        }
    }

    /// The corner of a plate's focus ring.
    pub(super) fn corner(&self) -> f32 {
        if self.style == BarStyle::Premium { 6.0 } else { 0.0 }
    }

    pub(super) fn finish(&self) -> GlyphFinish {
        crate::ui::status::glyph_finish(self.style)
    }

    /// Whether `target` is under the pointer, and whether it is pressed.
    pub(super) fn is_hot(&self, target: WindowTarget) -> (bool, bool) {
        (self.hover == Some(target), self.pressed == Some(target))
    }

    /// Whether `target` draws the focus ring.
    pub(super) fn shows_focus(&self, target: WindowTarget) -> bool {
        self.focus_visible && self.focus == Some(target)
    }

    /// The hairline ink of the rail's edge and the title's foot.
    pub(super) fn divider(&self) -> crate::render::Color {
        match self.style {
            BarStyle::Premium => self.palette.stroke_subtle,
            BarStyle::Console => self.palette.stroke_strong,
        }
    }
}

/// Draw the body of the window.
pub(in crate::ui) fn draw_history_body(context: &mut RenderContext<'_>, scene: &Scene<'_>) -> Result<Drawn, RenderError> {
    let mut drawn = Drawn::default();
    let frame = scene.state.frame(scene.size, scene.title);
    draw_strip(context, scene, &frame, &mut drawn)?;
    draw_rail(context, scene, &frame, &mut drawn)?;
    draw_list(context, scene, &frame, &mut drawn)?;
    draw_dock(context, scene, &frame, &mut drawn)?;
    draw_foot(context, scene, &frame)?;
    draw_sheet(context, scene, &frame, &mut drawn)?;
    draw_toast(context, scene, &frame, &mut drawn)?;
    draw_menu(context, scene, &mut drawn)?;
    Ok(drawn)
}

/// The list: the lines in view, clipped to it, and its thumb.
fn draw_list(context: &mut RenderContext<'_>, scene: &Scene<'_>, frame: &Frame, drawn: &mut Drawn) -> Result<(), RenderError> {
    let (state, list) = (scene.state, frame.list);
    if let Some(empty) = state.empty() {
        return context.with_clip(list, |context| draw_empty(context, scene, list, empty, drawn));
    }
    let scroll = state.scrolled(list.height());
    let pan = state.pan(frame.main);
    let colours = state.colours_view();
    context.with_clip(list, |context| {
        for placed in state.lines(list.height()) {
            let top = list.top + placed.top - scroll;
            match placed.line {
                Line::Header(place) if colours => draw_colour_header(context, scene, (list, top), place)?,
                Line::Row(place) if colours => draw_colour_row(context, scene, (list, top), place, drawn)?,
                Line::Header(place) => draw_header(context, scene, (list, top), place)?,
                Line::Row(place) => draw_row(context, scene, (list, list), (top, place), drawn)?,
                Line::Cells { section, first, count } => {
                    draw_cells(context, scene, (frame.main, list), (top, section, first, count), (pan, drawn))?;
                }
            }
        }
        Ok(())
    })?;
    if let Some(thumb) = frame.thumb(state.content_height(), scroll) {
        let shape = match scene.style {
            BarStyle::Premium => Shape::RoundedRect { bounds: thumb, radius: 2.0 },
            BarStyle::Console => Shape::Rect(thumb),
        };
        let (hovered, pressed) = scene.is_hot(WindowTarget::Thumb);
        let ink = if hovered || pressed { scene.palette.text_tertiary } else { scene.palette.stroke_strong };
        context.fill_shape(&shape, Fill::Solid(ink))?;
        // The thumb and its track answer before the rows, which run under them.
        let grip = LogicalRect { left: frame.track().left, top: thumb.top, right: thumb.right + 2.0, bottom: thumb.bottom };
        drawn.hits.splice(0..0, [(grip, WindowTarget::Thumb), (frame.track(), WindowTarget::Track)]);
    }
    Ok(())
}

/// One row at `top`, hit where `list` shows it.
fn draw_row(
    context: &mut RenderContext<'_>,
    scene: &Scene<'_>,
    (main, list): (LogicalRect, LogicalRect),
    (top, place): (f32, usize),
    drawn: &mut Drawn,
) -> Result<(), RenderError> {
    let state = scene.state;
    let Some(item) = state.item(place) else {
        return Ok(());
    };
    let (row, key) = (&item.row, item.row.key);
    drawn.on_screen.push(key);
    let pointed = matches!(scene.hover, Some(WindowTarget::Row(held) | WindowTarget::Action(held, _) | WindowTarget::Dead(held)) if held == key);
    let ring = scene.focus == Some(WindowTarget::List) && scene.focus_visible && state.cursor() == Some(key);
    let copied = state.copied_for(key, scene.now);
    let hot = pointed || ring;
    let selected = state.is_selected(key);
    let boxes = RowBoxes::at(main.left, main.right, top, (hot && copied.is_none(), row.actions.len()));
    let title = state.trimmed_title(key, &row.title, boxes.first.width(), &|text| context.measure_text(text, TextStyle::BodyStrong).width);
    let on_action = |target: Option<WindowTarget>| match target {
        Some(WindowTarget::Action(held, act)) if held == key => row.actions.iter().position(|action| action.act == act),
        _ => None,
    };
    let look = RowLook {
        title: &title,
        thumb: state.thumb_of(key, row.thumb),
        hovered: hot && !selected,
        pressed: scene.pressed == Some(WindowTarget::Row(key)),
        ring,
        copied,
        action_hovered: on_action(scene.hover),
        action_pressed: on_action(scene.pressed),
    };
    if selected {
        // A wash over the plate and a bar at its left, which hover leaves alone.
        context.fill_shape(&control_plate(scene.style, boxes.plate, 6.0), Fill::Solid(scene.palette.accent_wash))?;
        let bar_top = boxes.plate.top + (boxes.plate.height() - SELECTED_BAR) / 2.0;
        context.fill_rect(rect(boxes.plate.left, bar_top, boxes.plate.left + 3.0, bar_top + SELECTED_BAR), scene.palette.accent)?;
    }
    draw_history_row(context, (scene.palette, scene.style, scene.catalog), row, (&boxes, &look))?;
    if selected && state.selection_len() > 1 {
        draw_check_badge(context, scene, (boxes.well.left + 4.0, boxes.well.top + 4.0))?;
    }
    let shown = |bounds: LogicalRect| LogicalRect { top: bounds.top.max(list.top), bottom: bounds.bottom.min(list.bottom), ..bounds };
    for (action, bounds) in row.actions.iter().zip(&boxes.actions) {
        let target = if action.enabled && copied.is_none() { WindowTarget::Action(key, action.act) } else { WindowTarget::Dead(key) };
        drawn.hits.push((shown(*bounds), target));
    }
    drawn.hits.push((shown(boxes.plate), WindowTarget::Row(key)));
    Ok(())
}

/// A group's header at `top`: its words, the date of Today and Yesterday,
/// and a rule to the right edge.
fn draw_header(context: &mut RenderContext<'_>, scene: &Scene<'_>, (main, top): (LogicalRect, f32), place: usize) -> Result<(), RenderError> {
    let Some(section) = scene.state.section(place) else {
        return Ok(());
    };
    let Some(group) = section.group else {
        return Ok(());
    };
    let key: TextKey = match group {
        DayGroup::Today => HISTORY_DAY_TODAY,
        DayGroup::Yesterday => HISTORY_DAY_YESTERDAY,
        DayGroup::ThisWeek => HISTORY_DAY_WEEK,
        DayGroup::Earlier => HISTORY_DAY_EARLIER,
    };
    let palette = scene.palette;
    let words = match scene.style {
        BarStyle::Premium => scene.catalog.text(key).to_owned(),
        BarStyle::Console => console_upper(scene.catalog.text(key)),
    };
    let label_width = context.measure_text(&words, TextStyle::Label).width.ceil();
    let date = section.date.map(|date| {
        let text = short_date(scene.catalog, date);
        let width = context.measure_text(&text, TextStyle::Caption).width.ceil();
        (text, width)
    });
    let label = rect(main.left + HEADER_LEFT, top, main.left + HEADER_LEFT + label_width, top + HEADER);
    context.draw_text(&words, TextStyle::Label, label, palette.text_secondary, TextAlignment::Leading)?;
    let mut right = label.right;
    if let Some((text, width)) = date {
        let place = rect(right + HEADER_GAP, top, right + HEADER_GAP + width, top + HEADER);
        context.draw_text(&text, TextStyle::Caption, place, palette.text_tertiary, TextAlignment::Leading)?;
        right = place.right;
    }
    let scale = context.dpi_scale();
    let line = scale.snap(top + HEADER / 2.0);
    let rule = rect(right + HEADER_GAP, line, main.right - HEADER_LEFT, line + scale.device_pixel());
    if rule.width() > 0.0 {
        context.fill_rect(rule, palette.stroke_subtle)?;
    }
    Ok(())
}

/// The foot of a list cut at its count.
fn draw_foot(context: &mut RenderContext<'_>, scene: &Scene<'_>, frame: &Frame) -> Result<(), RenderError> {
    let (Some(foot), Some(count)) = (frame.foot, scene.state.cut()) else {
        return Ok(());
    };
    let words = scene.catalog.fill(HISTORY_LATEST, [&count.to_string()]);
    // Centred on the list, which a docked column leaves.
    let beside = LogicalRect { right: frame.list.right, ..foot };
    context.draw_text(&words, TextStyle::Caption, beside, scene.palette.text_tertiary, TextAlignment::Center)
}
