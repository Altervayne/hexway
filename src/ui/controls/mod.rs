//! The controls every surface draws with: the keycap, the focus ring, the
//! segmented choice, the switch and the checkbox, buttons, the accent
//! swatches, the text field with the text model every field edits through,
//! the hotkey well, and the word breaker.

// Submodules.
mod button;
mod checkbox;
mod chord_well;
mod flow;
mod focus_ring;
mod keycap;
mod screen_map;
mod seed_track;
mod segmented;
mod swatches;
mod switch;
mod text_edit;
mod text_field;
mod wrap;

pub(super) use button::{
    BUTTON_HEIGHT, ButtonKind, ButtonState, SMALL_BUTTON_HEIGHT, button_width, draw_button,
};
pub(super) use checkbox::{CHECKBOX_SIDE, draw_checkbox};
pub(super) use chord_well::{WELL_HEIGHT, WellContent, draw_chord_well, well_width};
pub(super) use flow::{flow, widest_line};
pub(super) use focus_ring::draw_focus_ring;
pub(super) use keycap::draw_keycap;
pub(super) use screen_map::{desktop_layout, edge_strip};
pub(super) use segmented::{
    SegmentedLook, draw_corner_ticks, draw_segmented, segmented_size,
};
#[cfg(test)]
pub(super) use swatches::SWATCH_CELL_WIDTH;
pub(super) use swatches::{
    SWATCH_GAP, Swatch, draw_swatches, swatch_cell_width, swatch_cells, swatches_size,
};
pub(super) use seed_track::{
    ChannelRange, SeedChannel, TrackLook, channel_values, colour_of, draw_seed_track, fraction_at,
    track_stops,
};
pub(super) use switch::{SWITCH_HEIGHT, SWITCH_WIDTH, draw_switch};
pub(super) use text_edit::TextEdit;
pub(super) use text_field::{FIELD_HEIGHT, FieldLook, draw_text_field};
pub(super) use wrap::wrap;
