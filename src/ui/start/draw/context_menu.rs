//! A context menu, painted into its own layer: a raised plate with its
//! shadow, its rows (`menu_rows`), a locked row that says where it is set,
//! and the inline confirm a destructive row expands into. It opens at the
//! pointer and stays inside Start, opening upward when there is no room
//! below and wrapping into columns side by side when Start is too short for
//! its rows; the account's opens downward under the side panel's head, or
//! upward from the foot line in the footer layout. An
//! app's jump list well, leading the menu, is painted under its rows. A
//! cascade opens beside its row on a plate of its own, toward the grid
//! column: left of the menu while the panel is on the right, right of it
//! while the panel is on the left.

// -- Std Imports --
use std::time::Instant;

// -- Crate Imports --
use super::menu_layout::{PADDING, ROW, menu_boxes, menu_columns, menu_room, row_heights, well_len, well_rect};
use crate::config::PanelSide;
use crate::ui::start::edit::MenuRow;
use crate::render::theme::Palette;
use crate::render::{
    Error as RenderError, Fill, LogicalPoint, LogicalRect, RenderContext, Shadow, TextAlignment, TextStyle,
};
use crate::ui::start::confirm::ConfirmPlace;
use crate::ui::start::{Start, Target};

const CONFIRM_EXTRA: f32 = 40.0;
/// Room around the plate in its layer for its shadow.
pub(in crate::ui::start) const CONTEXT_MARGIN: f32 = 24.0;

impl Start {
    /// The row the open confirm expands, in the context menu.
    fn confirming_row(&self) -> Option<usize> {
        match self.confirm.as_ref()?.place {
            ConfirmPlace::Context(row) => Some(row),
            _ => None,
        }
    }

    /// The open menu's plate and each row's box.
    pub(in crate::ui::start) fn context_menu_layout(&self) -> Option<(LogicalRect, Vec<LogicalRect>)> {
        let menu = self.arrange.menu.as_ref()?;
        let grown = self
            .confirming_row()
            .map(|row| (row, CONFIRM_EXTRA + self.arrange.menu_fit.stacked_extra()));
        let heights = row_heights(&menu.rows, grown);
        let well = well_len(&menu.rows);
        let (lengths, total) = menu_columns(&heights, well, menu_room(self.size.height));
        let width = self.arrange.menu_fit.context_width;
        let plate_width = width * lengths.len() as f32;
        let left = menu.anchor.x.clamp(8.0, (self.size.width - 8.0 - plate_width).max(8.0));
        let below = menu.anchor.y;
        let top = if below + total <= self.size.height - 8.0 {
            below
        } else {
            (menu.anchor.y - total).max(8.0)
        };
        let plate = LogicalRect {
            left: left.round(),
            top: top.round(),
            right: left.round() + plate_width,
            bottom: top.round() + total,
        };
        let rows = menu_boxes(&heights, (&lengths, well), (plate.left, plate.top), width);
        Some((plate, rows))
    }

    /// The open cascade's plate, each row's box, and how many rows a column
    /// holds: beside the menu toward the grid column, its first row level
    /// with the row it opened from, kept inside Start.
    pub(in crate::ui::start) fn cascade_layout(&self) -> Option<(LogicalRect, Vec<LogicalRect>, usize)> {
        let cascade = self.arrange.menu.as_ref()?.cascade.as_ref()?;
        let (menu, boxes) = self.context_menu_layout()?;
        let parent = boxes.get(cascade.parent)?;
        let heights = row_heights(&cascade.rows, None);
        let well = well_len(&cascade.rows);
        let (lengths, total) = menu_columns(&heights, well, menu_room(self.size.height));
        let width = self.arrange.menu_fit.cascade_width;
        let plate_width = width * lengths.len() as f32;
        let left = match self.side {
            PanelSide::Right => menu.left - plate_width + PADDING,
            PanelSide::Left => menu.right - PADDING,
        };
        let left = left.clamp(8.0, (self.size.width - 8.0 - plate_width).max(8.0)).round();
        let top = (parent.top - PADDING).min(self.size.height - 8.0 - total).max(8.0).round();
        let plate = LogicalRect {
            left,
            top,
            right: left + plate_width,
            bottom: top + total,
        };
        let per_column = lengths.first().copied().unwrap_or(1);
        Some((plate, menu_boxes(&heights, (&lengths, well), (left, top), width), per_column))
    }

    /// The menu and its cascade, for the pointer, above everything under
    /// them.
    pub(in crate::ui::start) fn record_context_menu_hits(&mut self) {
        let Some((plate, rows)) = self.context_menu_layout() else {
            return;
        };
        self.hits.push((plate, Target::ContextPlate));
        let selectable: Vec<bool> = self.arrange.menu.iter().flat_map(|menu| menu.rows.iter().map(MenuRow::is_selectable)).collect();
        for (index, row) in rows.into_iter().enumerate() {
            // A well's header and headings are never chosen: the plate takes them.
            if !selectable.get(index).copied().unwrap_or(true) {
                continue;
            }
            let confirming = self.confirming_row() == Some(index);
            let head = LogicalRect {
                bottom: row.top + ROW,
                ..row
            };
            self.hits.push((head, Target::ContextRow(index)));
            if confirming {
                let (accept, cancel) = self.menu_confirm_buttons(head);
                self.hits.push((accept, Target::ConfirmYes));
                self.hits.push((cancel, Target::ConfirmNo));
            }
        }
        if let Some((plate, rows, _)) = self.cascade_layout() {
            self.hits.push((plate, Target::ContextPlate));
            for (index, row) in rows.into_iter().enumerate() {
                self.hits.push((row, Target::CascadeRow(index)));
            }
        }
    }

    /// The menu's layer: its plate, its rows, the open confirm, its cascade.
    pub(super) fn draw_context_menu(&self, context: &mut RenderContext<'_>, palette: &Palette) -> Result<(), RenderError> {
        let (Some((plate, rows)), Some(menu)) = (self.context_menu_layout(), self.arrange.menu.as_ref()) else {
            return Ok(());
        };
        self.draw_menu_plate(context, palette, plate)?;
        if let Some(well) = well_rect(&rows, well_len(&menu.rows)) {
            self.draw_jump_well(context, palette, well)?;
        }
        let confirm = self.confirm.as_ref().filter(|_| self.confirming_row().is_some());
        let question = confirm.and_then(|confirm| Some((self.confirming_row()?, confirm.question.as_str())));
        self.draw_menu_rows(context, palette, (&menu.rows, &rows), (plate, menu.selected), question)?;
        if let (Some(confirm), Some(row)) = (confirm, self.confirming_row().and_then(|row| rows.get(row))) {
            let armed = confirm.is_armed(Instant::now());
            let critical = if armed {
                palette.status_critical
            } else {
                palette.status_critical.with_alpha(0.5)
            };
            let head = LogicalRect {
                bottom: row.top + ROW,
                ..*row
            };
            let (accept, cancel) = self.menu_confirm_buttons(head);
            context.outline_shape(&self.plate_shape(accept, 6.0), critical)?;
            let fit = &self.arrange.menu_fit;
            context.draw_text(&fit.accept.0, TextStyle::Caption, accept, critical, TextAlignment::Center)?;
            context.fill_shape(&self.plate_shape(cancel, 6.0), Fill::Solid(palette.surface_control))?;
            context.draw_text(&fit.cancel.0, TextStyle::Caption, cancel, palette.text_primary, TextAlignment::Center)?;
        }
        if let (Some((plate, rows, _)), Some(cascade)) = (self.cascade_layout(), menu.cascade.as_ref()) {
            self.draw_menu_plate(context, palette, plate)?;
            if let Some(well) = well_rect(&rows, well_len(&cascade.rows)) {
                self.draw_jump_well(context, palette, well)?;
            }
            self.draw_menu_rows(context, palette, (&cascade.rows, &rows), (plate, cascade.selected), None)?;
        }
        Ok(())
    }

    /// A menu's raised plate and its shadow.
    fn draw_menu_plate(&self, context: &mut RenderContext<'_>, palette: &Palette, plate: LogicalRect) -> Result<(), RenderError> {
        let shape = self.plate_shape(plate, 8.0);
        let shadow = Shadow {
            offset: LogicalPoint { x: 0.0, y: 4.0 },
            blur: 12.0,
            color: palette.shadow_key,
        };
        context.draw_shadow(&[shape], shadow)?;
        context.fill_shape(&shape, Fill::Solid(palette.surface_raised))?;
        context.outline_shape(&shape, palette.stroke_subtle)
    }

    /// A menu confirm's two buttons, under the row's head.
    fn menu_confirm_buttons(&self, head: LogicalRect) -> (LogicalRect, LogicalRect) {
        self.arrange.menu_fit.buttons(head.left + 8.0, head.bottom + 6.0)
    }
}
