//! One row laid out: its control beside its text, right-aligned, or under
//! it when the text would be left too narrow. The reset cell's room is kept
//! whether or not it shows, so its coming and going never moves the control
//! under the pointer; a control too wide for the row wraps inside it. A note
//! before the help wraps short of the action that ends it.

// -- Crate Imports --
use super::content::{may_reset, row_text};
use super::control_size::control_size;
use super::copy;
use super::inline_confirm::confirm_height;
use super::layout::{LayoutInput, RowLayout, rect};
use super::rows::RowSpec;
use crate::render::TextStyle;
use crate::ui::controls::wrap;

const ROW_PADDING_Y: f32 = 10.0;
const ROW_PADDING_X: f32 = 16.0;
pub(in crate::ui) const ROW_MINIMUM: f32 = 56.0;
const LABEL_LINE: f32 = 20.0;
const HELP_LINE: f32 = 16.0;
const NOTE_LINE: f32 = 20.0;
/// The room a lock's line keeps for its glyph and for its Open action.
pub(in crate::ui) const LOCK_GLYPH_ROOM: f32 = 20.0;
pub(in crate::ui) const LOCK_OPEN_ROOM: f32 = 48.0;

/// The narrowest a row's text may be beside its control.
const TEXT_NARROWEST: f32 = 240.0;
/// The reset glyph's cell and its gap before the control.
pub(in crate::ui) const RESET_CELL: f32 = 24.0;
const RESET_GAP: f32 = 8.0;

/// One row at `top`.
pub(in crate::ui) fn lay_out_row(
    input: &LayoutInput<'_>,
    spec: RowSpec,
    top: f32,
    separated: bool,
) -> RowLayout {
    let measure = input.measure;
    let left = input.column_left;
    let right = left + input.column_width;
    let text = row_text(
        input.model,
        spec,
        input.note,
        (input.recording == Some(spec.id), input.screen),
        input.catalog,
    );
    let confirming = input.confirming == Some(spec.id);
    // The reset cell's room is kept whether or not it shows, so its coming
    // and going never moves the control under the pointer.
    let reset_room = if may_reset(spec) {
        RESET_CELL + RESET_GAP
    } else {
        0.0
    };
    let inner_width = input.column_width - ROW_PADDING_X * 2.0;
    let room = inner_width - reset_room;
    let mut control = control_size(
        input.model,
        spec,
        confirming,
        input.band_menu,
        room,
        measure,
        input.catalog,
    );
    if confirming {
        control.height = confirm_height(input.model, spec.id, inner_width, measure, input.catalog);
    }
    let wide =
        control.forced_wide || inner_width - control.width - reset_room - 16.0 < TEXT_NARROWEST;
    let text_width = if wide {
        inner_width - reset_room
    } else {
        inner_width - control.width - reset_room - 16.0
    };
    let caption = |text: &str| measure(text, TextStyle::Caption);
    // A lock's line starts after its glyph and ends with Open, so it wraps
    // short of both and is never cut.
    let help_width = if text.locked() {
        text_width - LOCK_GLYPH_ROOM - LOCK_OPEN_ROOM
    } else {
        text_width
    };
    let mut help_lines = match &text.lead {
        Some(lead) => wrap(
            &caption,
            lead,
            (text_width - lead_action_room(input)).max(80.0),
        ),
        None => Vec::new(),
    };
    let lead_lines = help_lines.len();
    if !text.help.is_empty() {
        help_lines.extend(wrap(&caption, &text.help, help_width.max(80.0)));
    }
    let mut text_height = LABEL_LINE;
    if !help_lines.is_empty() {
        text_height += 2.0 + help_lines.len() as f32 * HELP_LINE;
    }
    if text.note.is_some() {
        text_height += NOTE_LINE;
    }
    let text_left = left + ROW_PADDING_X;
    let content_top = top + ROW_PADDING_Y;
    let (height, control_box) = if wide {
        let control_top = content_top + text_height + 10.0;
        let control_box = rect(
            text_left,
            control_top,
            text_left + control.width,
            control_top + control.height,
        );
        (
            text_height + 10.0 + control.height + ROW_PADDING_Y * 2.0,
            control_box,
        )
    } else {
        let height = (text_height.max(control.height) + ROW_PADDING_Y * 2.0).max(ROW_MINIMUM);
        let center = top + height / 2.0;
        let control_right = right - ROW_PADDING_X;
        let control_box = rect(
            control_right - control.width,
            (center - control.height / 2.0).floor(),
            control_right,
            (center - control.height / 2.0).floor() + control.height,
        );
        (height, control_box)
    };
    let label_top = if wide {
        content_top
    } else {
        (top + (height - text_height) / 2.0).floor()
    };
    let reset = text.resettable.then(|| {
        let cell_right = if wide {
            right - ROW_PADDING_X
        } else {
            control_box.left - RESET_GAP
        };
        let center = label_top + LABEL_LINE / 2.0;
        rect(
            cell_right - RESET_CELL,
            center - RESET_CELL / 2.0,
            cell_right,
            center + RESET_CELL / 2.0,
        )
    });
    RowLayout {
        spec,
        label_box: rect(
            text_left,
            label_top,
            text_left + text_width,
            label_top + LABEL_LINE,
        ),
        help_lines,
        lead_lines,
        bounds: rect(left, top, right, top + height),
        control: control_box,
        reset,
        separated,
        text,
    }
}

/// The room a note's action keeps at the end of its last line: the gap
/// before it and its plate.
pub(in crate::ui) fn lead_action_room(input: &LayoutInput<'_>) -> f32 {
    let action = (input.measure)(input.catalog.text(copy::GO_TO_SCREENS), TextStyle::Caption);
    8.0 + action.ceil() + 12.0
}
