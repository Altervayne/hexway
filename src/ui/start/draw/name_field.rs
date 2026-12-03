//! The name field a rename types into: a control-coloured box with an accent
//! frame and a heavier accent line at its foot, the text with its selection
//! or its caret, scrolled so the caret stays in view, and the account's
//! placeholder while it is empty. On a tile it sits over the tile's lower
//! edge (in edit mode just above its size handle, which stays free), at
//! least 136 wide and kept inside Start; on a tab, over its pill; on
//! the open folder it takes the panel's title; the page's name field sits in
//! edit mode's toolbar; the account's sits over the name at the side
//! panel's head, and a side panel item's over its row or under its icon.

// -- Crate Imports --
use crate::config::{StartItem, TabAddress};
use crate::render::theme::Palette;
use crate::render::{Error as RenderError, Fill, LogicalRect, RenderContext, TextAlignment};
use crate::ui::controls::{FieldLayout, slid};
use crate::ui::start::account::account_words::NAME_PLACEHOLDER;
use crate::ui::start::edit::NameSubject;
use crate::ui::start::{Start, Target};

const FIELD_HEIGHT: f32 = 28.0;
const FIELD_MINIMUM: f32 = 136.0;
const PADDING: f32 = 8.0;

impl Start {
    /// Where the name field of a tile or folder rename sits, in Start's DIPs.
    pub(in crate::ui::start) fn name_field_rect(&self) -> Option<LogicalRect> {
        let field = self.arrange.name.as_ref()?;
        if let NameSubject::Account { .. } = field.subject {
            return Some(self.account_field_rect());
        }
        if let NameSubject::Tab(tab) = &field.subject {
            return self.tab_field_rect(tab);
        }
        if let NameSubject::Side { control, .. } = &field.subject {
            return self.side_field_rect(*control);
        }
        let NameSubject::Item(address) = &field.subject else {
            return None;
        };
        if address.page != self.page {
            return None;
        }
        let item = match (address.folder_index, self.arrange.folder) {
            (Some(inner), Some(_)) => self.folder_item_rect(inner)?,
            (None, Some(_)) if self.holds_open_folder(address) => {
                let panel = self.folder_panel_rect()?;
                return Some(LogicalRect {
                    left: panel.left + 12.0,
                    top: panel.top + 10.0,
                    right: panel.right - 64.0,
                    bottom: panel.top + 10.0 + FIELD_HEIGHT,
                });
            }
            _ => match address.tab {
                Some(spot) => self.inner_place(address.index, spot.index)?,
                None => self.item_places().into_iter().find(|(index, _)| *index == address.index)?.1,
            },
        };
        let width = item.width().max(FIELD_MINIMUM);
        let center = (item.left + item.right) / 2.0;
        let left = (center - width / 2.0).clamp(8.0, self.size.width - 8.0 - width);
        // In edit mode the field stops above the item's size handle, so the
        // handle can still be pressed while the name is typed.
        let named = self.addressed_item(address).filter(|_| address.folder_index.is_none());
        let foot = named.map_or(item.bottom, |named| self.clear_of_handle(named, item)).min(item.bottom - 6.0);
        let top = (foot - FIELD_HEIGHT).clamp(8.0, self.size.height - 8.0 - FIELD_HEIGHT);
        Some(LogicalRect {
            left: left.round(),
            top: top.round(),
            right: left.round() + width,
            bottom: top.round() + FIELD_HEIGHT,
        })
    }

    /// A tab's name field: over its pill, at least 136 wide, kept inside
    /// Start.
    fn tab_field_rect(&self, tab: &TabAddress) -> Option<LogicalRect> {
        if tab.panel.page != self.page {
            return None;
        }
        let strip = &self.panels.strips.iter().find(|(index, _)| *index == tab.panel.index)?.1;
        let pill = strip.pill(tab.index).or(strip.pills.first().map(|(_, pill)| *pill))?;
        let width = pill.width().max(FIELD_MINIMUM);
        let left = pill.left.clamp(8.0, self.size.width - 8.0 - width);
        Some(LogicalRect {
            left: left.round(),
            top: pill.top,
            right: left.round() + width,
            bottom: pill.top + FIELD_HEIGHT,
        })
    }

    /// A side panel item's name field: over its row, or under its icon, at
    /// least 136 wide and kept inside the panel.
    fn side_field_rect(&self, control: Target) -> Option<LogicalRect> {
        let place = self.hits.iter().find(|(_, hit)| *hit == control)?.0;
        let side = self.geometry().side;
        let width = place.width().max(FIELD_MINIMUM);
        let left = place.left.clamp(side.left + 8.0, side.right - 8.0 - width);
        let middle = match control {
            Target::SideIcon(..) => place.bottom + FIELD_HEIGHT / 2.0,
            _ => (place.top + place.bottom) / 2.0,
        };
        let top = (middle - FIELD_HEIGHT / 2.0).round();
        Some(LogicalRect {
            left: left.round(),
            top,
            right: left.round() + width,
            bottom: top + FIELD_HEIGHT,
        })
    }

    /// The field, for the pointer: a press inside it keeps it open.
    pub(super) fn record_name_field_hits(&mut self) {
        if let Some(field) = self.name_field_rect() {
            self.hits.push((field, Target::NameField));
        }
    }

    /// The name field layer.
    pub(super) fn draw_name_field(
        &mut self,
        context: &mut RenderContext<'_>,
        palette: &Palette,
    ) -> Result<(), RenderError> {
        match self.name_field_rect() {
            Some(bounds) => self.draw_field_in(context, palette, bounds),
            None => Ok(()),
        }
    }

    /// The field's box, text and caret in `bounds`; where its text fell is
    /// kept for the pointer.
    pub(super) fn draw_field_in(
        &mut self,
        context: &mut RenderContext<'_>,
        palette: &Palette,
        bounds: LogicalRect,
    ) -> Result<(), RenderError> {
        let Some(field) = &self.arrange.name else {
            return Ok(());
        };
        // In the search row the field is the row itself: no box, and the
        // row's divider turns accent.
        let unboxed = self.renaming_in_search();
        if !unboxed {
            let shape = self.plate_shape(bounds, 6.0);
            context.fill_shape(&shape, Fill::Solid(palette.surface_control))?;
            context.outline_shape(&shape, palette.accent)?;
            let foot = LogicalRect {
                left: bounds.left + 2.0,
                top: bounds.bottom - 2.0,
                right: bounds.right - 2.0,
                bottom: bounds.bottom,
            };
            context.fill_rect(foot, palette.accent)?;
        }
        let text = field.text.text();
        let padding = if unboxed { 0.0 } else { PADDING };
        let text_box = LogicalRect {
            left: bounds.left + padding,
            right: bounds.right - padding,
            ..bounds
        };
        let middle = (bounds.top + bounds.bottom) / 2.0;
        let style = self.field_text_style();
        let line = style.line_box();
        if text.is_empty() && self.editing_account_name() {
            let words = self.text(NAME_PLACEHOLDER);
            context.draw_text(words, style, text_box, palette.text_tertiary, TextAlignment::Leading)?;
        }
        // The text slides only as far as keeps the caret in view; a whole
        // selection shows its start.
        let stops = context.caret_stops(text, style);
        let width = stops.last().copied().unwrap_or_default();
        let before = stops.get(field.text.caret()).copied().unwrap_or(width);
        let room = text_box.width() - 3.0;
        let kept = self.fields.name.as_ref().map_or(0.0, FieldLayout::shift);
        let shift = match field.text.selects_all() {
            true => 0.0,
            false => slid(kept, before, width, room),
        };
        let drawn = LogicalRect {
            left: text_box.left - shift,
            right: text_box.left - shift + width.max(room) + 1.0,
            ..text_box
        };
        let layout = FieldLayout::new(text_box, drawn.left, &stops);
        let selection = field.text.selection();
        context.with_clip(text_box, |context| {
            if let Some((start, end)) = selection {
                let selected = LogicalRect {
                    left: layout.stop(start),
                    top: middle - (line - 2.0) / 2.0,
                    right: layout.stop(end),
                    bottom: middle + (line - 2.0) / 2.0,
                };
                context.fill_rect(selected, palette.text_selection)?;
            }
            context.draw_text(text, style, drawn, palette.text_primary, TextAlignment::Leading)
        })?;
        if selection.is_none() {
            let x = (text_box.left + before - shift + 1.0).min(text_box.right);
            let caret = LogicalRect {
                left: x,
                top: middle - (line - 4.0) / 2.0,
                right: x + 2.0,
                bottom: middle + (line - 4.0) / 2.0,
            };
            context.fill_rect(caret, palette.accent)?;
        }
        self.fields.name = Some(layout);
        Ok(())
    }

    /// Whether the name field names the open folder itself.
    pub(super) fn renaming_open_folder(&self) -> bool {
        let Some(field) = &self.arrange.name else {
            return false;
        };
        matches!(&field.subject, NameSubject::Item(address)
            if address.folder_index.is_none() && self.holds_open_folder(address))
            && matches!(self.open_folder_item(), Some(StartItem::Folder { .. }))
    }
}
