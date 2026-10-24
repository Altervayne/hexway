//! The side panel's items in edit mode: a frame in `stroke_strong` round
//! each (an action or a divider inset 2, each icon its own cell), a remove
//! button inline at a row's end or over an icon's corner (none on the head
//! or the foot), an empty icon row's "Drag actions here", and the keyboard's
//! focus on a divider or an empty row, which are stops only here; and while
//! one is dragged, it outlined in place and where it lands. The remove
//! buttons answer above everything in the panel, inside the circle drawn.

// -- Crate Imports --
use super::edit_marks::badge_box;
use crate::render::theme::Palette;
use crate::render::{Error as RenderError, Fill, LogicalRect, RenderContext, TextAlignment, TextStyle};
use crate::ui::start::commands::SideSlot;
use crate::ui::start::side::SideDrop;
use crate::ui::start::side_panel::{BADGE_LEFT, CELL, INNER_LEFT, INNER_RIGHT, SidePlace, icon_cell};
use crate::ui::start::start_copy::DRAG_ACTIONS_HERE;
use crate::ui::start::{Start, Target};

/// A row's frame: inset 2 from its slot.
fn row_frame(left: f32, place: SidePlace) -> LogicalRect {
    LogicalRect {
        left: left + INNER_LEFT,
        top: place.top + 2.0,
        right: left + INNER_RIGHT,
        bottom: place.top + place.height - 2.0,
    }
}

/// A row's remove button: 20 across at its end, on its middle.
fn row_badge(left: f32, place: SidePlace) -> LogicalRect {
    let middle = place.top + place.height / 2.0;
    LogicalRect {
        left: left + BADGE_LEFT,
        top: middle - 10.0,
        right: left + BADGE_LEFT + 20.0,
        bottom: middle + 10.0,
    }
}

/// An icon's cell, in Start's DIPs.
fn cell_at(left: f32, place: SidePlace, entry: usize) -> LogicalRect {
    let cell = icon_cell(place.top, entry);
    LogicalRect {
        left: left + cell.left,
        right: left + cell.right,
        ..cell
    }
}

impl Start {
    /// Whether the panel shows its edit marks: in edit mode, unless
    /// `config.ini` sets it.
    pub(in crate::ui::start) fn side_editable(&self) -> bool {
        self.arrange.editing && !self.runs.commands.side_locked
    }

    /// The marks of the item in `place`.
    pub(super) fn draw_side_marks(
        &mut self,
        context: &mut RenderContext<'_>,
        palette: &Palette,
        left: f32,
        place: SidePlace,
    ) -> Result<(), RenderError> {
        let control = Target::SideItem(place.index);
        match self.runs.commands.side.get(place.index).cloned() {
            Some(SideSlot::Icons(entries)) if !entries.is_empty() => {
                for entry in 0..entries.len() {
                    let cell = cell_at(left, place, entry);
                    context.outline_shape(&self.control_shape(cell), palette.stroke_strong)?;
                    self.draw_remove_badge(context, palette, badge_box(cell))?;
                }
                return Ok(());
            }
            Some(SideSlot::Icons(_)) => {
                let well = LogicalRect {
                    left: left + INNER_LEFT,
                    top: place.top + 4.0,
                    right: left + INNER_RIGHT,
                    bottom: place.top + 4.0 + CELL,
                };
                context.outline_shape(&self.control_shape(well), palette.stroke_subtle)?;
                let words = self.text(DRAG_ACTIONS_HERE);
                context.draw_text(words, TextStyle::Caption, well, palette.text_tertiary, TextAlignment::Center)?;
                self.hits.push((row_frame(left, place), control));
            }
            Some(SideSlot::Divider) => {
                context.outline_shape(&self.control_shape(row_frame(left, place)), palette.stroke_strong)?;
                self.hits.push((row_frame(left, place), control));
            }
            Some(SideSlot::Action(_)) => {
                context.outline_shape(&self.control_shape(row_frame(left, place)), palette.stroke_strong)?;
            }
            None => return Ok(()),
        }
        if self.focus == Some(control) && !matches!(self.runs.commands.side.get(place.index), Some(SideSlot::Action(_))) {
            self.draw_focus(context, palette, row_frame(left, place), 6.0)?;
        }
        self.draw_remove_badge(context, palette, row_badge(left, place))
    }

    /// While an item or an icon is dragged in the panel, or a tile over it:
    /// what is held, outlined in accent in its place, and where it lands, an
    /// insertion line, or a full row's outline in the critical colour.
    pub(super) fn draw_side_drag(
        &self,
        context: &mut RenderContext<'_>,
        palette: &Palette,
        left: f32,
        slots: &[SidePlace],
    ) -> Result<(), RenderError> {
        let slot = |index: usize| slots.iter().find(|place| place.index == index).copied();
        let held = self.arrange.side_drag.map(|drag| drag.held);
        if let Some((held, place)) = held.and_then(|held| Some((held, slot(held.index)?))) {
            let held = match held.entry {
                Some(entry) => cell_at(left, place, entry),
                None => row_frame(left, place),
            };
            let shape = self.control_shape(held);
            context.fill_shape(&shape, Fill::Solid(palette.accent_wash))?;
            context.outline_shape(&shape, palette.accent)?;
        }
        let drop = match self.arrange.side_drag {
            Some(drag) => drag.drop,
            None => self.arrange.side_aim.and_then(|aim| aim.drop),
        };
        match drop {
            Some(SideDrop::Between { y, .. }) => {
                let line = LogicalRect {
                    left: left + INNER_LEFT,
                    top: y - 1.0,
                    right: left + INNER_RIGHT,
                    bottom: y + 1.0,
                };
                context.fill_rect(line, palette.accent)
            }
            Some(SideDrop::InRow { row, position }) => match slot(row) {
                Some(place) => {
                    let (x, top) = self.side_row_line(place.top, position);
                    let line = LogicalRect {
                        left: x - 1.0,
                        top,
                        right: x + 1.0,
                        bottom: top + 28.0,
                    };
                    context.fill_rect(line, palette.accent)
                }
                None => Ok(()),
            },
            Some(SideDrop::Full(row)) => match slot(row) {
                Some(place) => {
                    let well = LogicalRect {
                        left: left + INNER_LEFT,
                        top: place.top + 4.0,
                        right: left + INNER_RIGHT,
                        bottom: place.top + 4.0 + CELL,
                    };
                    context.stroke_shape(&self.control_shape(well), 2.0, palette.status_critical)
                }
                None => Ok(()),
            },
            Some(SideDrop::Grid { .. }) | None => Ok(()),
        }
    }

    /// The remove buttons of the items in `slots`, for the pointer, above
    /// everything else in the panel.
    pub(super) fn record_side_badges(&mut self, left: f32, slots: &[SidePlace]) {
        for place in slots {
            match self.runs.commands.side.get(place.index) {
                Some(SideSlot::Icons(entries)) if !entries.is_empty() => {
                    for entry in 0..entries.len() {
                        let badge = badge_box(cell_at(left, *place, entry));
                        self.hits.push((badge, Target::SideIconRemove(place.index, entry)));
                    }
                }
                Some(_) => self.hits.push((row_badge(left, *place), Target::SideRemove(place.index))),
                None => {}
            }
        }
    }
}
