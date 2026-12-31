//! Drawing a row's control in its box, by kind, recording where each part
//! answers: a segmented choice (with a field for a thickness of its own), a
//! switch or a checkbox, the accent swatches, the custom accent's field, a
//! hotkey's well and buttons, a button, a list of lines, and the inline
//! confirm that replaces a row's button while it asks. A locked row draws its
//! control's disabled colours and answers nothing.

// -- Crate Imports --
use super::SettingsView;
use super::control_size::{THICKNESS_FIELD_WIDTH, unit_width};
use super::layout::RowLayout;
use super::radio_lines::RadioLine;
use super::rows::{Control, RowId};
use super::screen_text::option_names;
use super::target::Target;
use super::values::custom_thickness;
use crate::render::theme::Palette;
use crate::render::{Error as RenderError, LogicalRect, RenderContext};
use crate::ui::controls::{
    BUTTON_HEIGHT, ButtonKind, ButtonState, FieldLook, SegmentedLook, draw_button, draw_checkbox,
    draw_focus_ring, draw_switch, draw_text_field,
};

impl SettingsView {
    /// Draw `row`'s control in `bounds`.
    pub(in crate::ui) fn draw_row_control(
        &mut self,
        context: &mut RenderContext<'_>,
        palette: &Palette,
        row: &RowLayout,
        bounds: LogicalRect,
    ) -> Result<(), RenderError> {
        let id = row.spec.id;
        let disabled = row.text.disabled();
        if self.draw_account_control(context, palette, row, bounds)?
            || self.draw_editor_control(context, palette, row, bounds)?
            || self.draw_colours_control(context, palette, row, bounds)?
            || self.draw_hive_control(context, palette, row, bounds)?
            || self.draw_status_control(context, palette, row, bounds)?
            || self.draw_shortcut_control(context, palette, row, bounds)?
        {
            return Ok(());
        }
        match row.spec.control {
            Control::Segmented(labels) | Control::Toggles(labels) => {
                let chosen = self.chosen(id);
                let hovered = match self.hover {
                    Some(Target::Segment(row, index)) if row == id => Some(index),
                    _ => None,
                };
                let countdown_field = id == RowId::Countdown && super::snap_rows::countdown_field_shown(&self.model);
                let track_width = bounds.width()
                    - if id == RowId::Thickness && custom_thickness(&self.model).is_some() {
                        let measure = |text: &str, style| context.measure_text(text, style).width;
                        8.0 + THICKNESS_FIELD_WIDTH + unit_width(&measure, self.catalog)
                    } else if countdown_field {
                        let measure = |text: &str, style| context.measure_text(text, style).width;
                        super::snap_field::field_room(&measure)
                    } else {
                        0.0
                    };
                let track = LogicalRect {
                    right: bounds.left + track_width,
                    ..bounds
                };
                let owned = option_names(&self.model, id, labels, self.catalog);
                let names: Vec<&str> = owned.iter().map(String::as_str).collect();
                let look = SegmentedLook {
                    labels: &names,
                    chosen,
                    hovered,
                    disabled,
                };
                let boxes = super::ring_page::draw_choice(context, palette, self.style, track, (&look, row.spec.control, &self.model))?;
                for (index, option) in boxes.iter().enumerate() {
                    if !disabled {
                        self.hits.push((*option, Target::Segment(id, index)));
                    }
                    let focused = self.shows_focus(Target::Segment(id, index));
                    if focused {
                        draw_focus_ring(context, palette, self.style, *option, 4.0)?;
                    }
                }
                if countdown_field {
                    self.draw_countdown_field(context, palette, track.right + 8.0, (bounds, disabled))?;
                } else if track.right < bounds.right {
                    self.draw_thickness_field(context, palette, track.right + 8.0, bounds, disabled)?;
                }
            }
            Control::Switch if self.confirms(id) => self.draw_inline_confirm(context, palette, id, bounds)?,
            Control::Switch | Control::Checkbox => {
                let on = self.toggled(id);
                if row.spec.control == Control::Switch {
                    draw_switch(context, palette, self.style, bounds, on, disabled)?;
                } else {
                    draw_checkbox(context, palette, self.style, bounds, on, disabled)?;
                }
                let target = Target::Toggle(id);
                if self.shows_focus(target) {
                    draw_focus_ring(context, palette, self.style, bounds, 6.0)?;
                }
                if !disabled {
                    let reach = LogicalRect {
                        left: bounds.left - 8.0,
                        top: bounds.top - 8.0,
                        right: bounds.right + 8.0,
                        bottom: bounds.bottom + 8.0,
                    };
                    self.hits.push((reach, target));
                }
            }
            Control::Swatches => self.draw_accent_swatches(context, palette, bounds, disabled)?,
            Control::HexField => {
                let editing = self
                    .field
                    .as_ref()
                    .filter(|field| field.row == Some(id))
                    .map(|field| &field.edit);
                // A new object colour starts empty; the accent's field shows
                // the accent.
                let current = match self.typed_text(id) {
                    Some(typed) => typed.to_owned(),
                    None if id == RowId::AddObjectColour => String::new(),
                    None => self.custom_accent_text(),
                };
                let look = FieldLook {
                    text: &current,
                    placeholder: "#RRGGBB",
                    editing,
                    refused: self.note.as_ref().is_some_and(|(row, _)| *row == id),
                    disabled,
                    lead: 0.0,
                    scroll: self.text_pointer.scroll(),
                };
                let caret = draw_text_field(context, palette, self.style, bounds, &look)?;
                if editing.is_some() {
                    self.caret = caret;
                }
                self.field_hit(context, palette, bounds, id, disabled)?;
            }
            Control::Hotkey => self.draw_hotkey(context, palette, row, bounds, disabled)?,
            Control::BandList => self.draw_band_list(context, palette, bounds, disabled)?,
            Control::Button(label) => {
                self.draw_row_button(
                    context,
                    palette,
                    bounds,
                    RowButton {
                        label: self.catalog.text(label),
                        target: Target::Button(id),
                        kind: ButtonKind::Plain,
                        disabled: row.text.waits.is_some_and(|waits| waits.holds),
                    },
                )?;
            }
            Control::Lines => self.draw_lines(context, palette, row, bounds)?,
            Control::Note | Control::Door(_) => {}
            Control::Updates => self.draw_update_buttons(context, palette, bounds)?,
            Control::Value => self.draw_row_value(context, palette, id, bounds)?,
            Control::Confirm(_) if self.confirms(id) => self.draw_inline_confirm(context, palette, id, bounds)?,
            Control::Confirm(label) => {
                self.draw_row_button(
                    context,
                    palette,
                    bounds,
                    RowButton {
                        label: self.catalog.text(label),
                        target: Target::Button(id),
                        kind: ButtonKind::Plain,
                        disabled,
                    },
                )?;
            }
            Control::Languages => self.draw_languages(context, palette, bounds, disabled)?,
            Control::Shells => self.draw_shells(context, palette, bounds, disabled)?,
            Control::Radio(labels) => {
                let names = option_names(&self.model, id, labels, self.catalog);
                let lines: Vec<RadioLine<'_>> = names
                    .iter()
                    .map(|name| RadioLine { name, after: None, off: false })
                    .collect();
                let chosen = self.chosen(id);
                self.draw_radio_lines(context, palette, bounds, (id, &lines), chosen, disabled)?;
            }
            Control::ScreenMap => self.draw_screen_map(context, palette, bounds)?,
            // A settings row's text field (the apps that keep the Windows
            // key); the editors' own controls are drawn by
            // `draw_editor_control` above.
            Control::TextField if id == RowId::LeaveWinKeyTo => {
                let editing = self
                    .field
                    .as_ref()
                    .filter(|field| field.row == Some(id))
                    .map(|field| &field.edit);
                let text = self.leave_win_key_to_text();
                let look = FieldLook {
                    text: &text,
                    placeholder: "",
                    editing,
                    refused: self.note.as_ref().is_some_and(|(row, _)| *row == id),
                    disabled,
                    lead: 0.0,
                    scroll: self.text_pointer.scroll(),
                };
                let caret = draw_text_field(context, palette, self.style, bounds, &look)?;
                if editing.is_some() {
                    self.caret = caret;
                }
                self.field_hit(context, palette, bounds, id, disabled)?;
            }
            Control::TextField
            | Control::PathField(_)
            | Control::Choices
            | Control::StepHead
            | Control::StepActions
            | Control::KindChips
            | Control::ZonePicker
            | Control::LayoutStage
            | Control::Theme
            | Control::HiveEditor
            | Control::Keys
            | Control::Ring
            | Control::ModuleCards
            | Control::Status => {}
            Control::EdgeCross => self.draw_edge_cross(context, palette, bounds, disabled)?,
            Control::AccountLayouts => self.draw_account_layouts(context, palette, bounds, disabled)?,
            Control::DockRooms => self.draw_dock_rooms(context, palette, bounds, disabled)?,
            Control::Pictures(_) | Control::PictureKeys(_) => self.draw_picture_row(context, palette, row, bounds)?,
        }
        Ok(())
    }

    /// A button in `bounds`.
    pub(in crate::ui) fn draw_row_button(
        &mut self,
        context: &mut RenderContext<'_>,
        palette: &Palette,
        bounds: LogicalRect,
        button: RowButton<'_>,
    ) -> Result<(), RenderError> {
        let RowButton {
            label,
            target,
            kind,
            disabled,
        } = button;
        let state = ButtonState {
            hovered: self.hover == Some(target),
            pressed: self.pressed == Some(target),
            disabled,
            small: bounds.height() < BUTTON_HEIGHT,
        };
        draw_button(context, palette, self.style, bounds, label, kind, state)?;
        if self.shows_focus(target) {
            draw_focus_ring(context, palette, self.style, bounds, 6.0)?;
        }
        if !disabled {
            self.hits.push((bounds, target));
        }
        Ok(())
    }

    /// A field's hit and focus ring.
    pub(in crate::ui) fn field_hit(
        &mut self,
        context: &mut RenderContext<'_>,
        palette: &Palette,
        bounds: LogicalRect,
        id: RowId,
        disabled: bool,
    ) -> Result<(), RenderError> {
        let target = Target::Field(id);
        let editing = self
            .field
            .as_ref()
            .is_some_and(|field| field.row == Some(id));
        if self.shows_focus(target) && !editing {
            draw_focus_ring(context, palette, self.style, bounds, 6.0)?;
        }
        if !disabled {
            self.hits.push((bounds, target));
        }
        Ok(())
    }
}

/// A button a row draws: its words, what it answers as, its kind, and
/// whether it is disabled.
pub(in crate::ui) struct RowButton<'a> {
    pub(in crate::ui) label: &'a str,
    pub(in crate::ui) target: Target,
    pub(in crate::ui) kind: ButtonKind,
    pub(in crate::ui) disabled: bool,
}
