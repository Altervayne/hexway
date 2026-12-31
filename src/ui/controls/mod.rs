//! The controls every surface draws with: the keycap, the focus ring, the
//! segmented choice, the switch and the checkbox, buttons, the caption
//! buttons of the windows Hexway draws its own caption for, the accent
//! swatches, the text field with the text model every field edits through,
//! the hotkey well, the slider, the icon button, the link rows and the toggle
//! tile, the word breaker, and how a floating chip lays its words out.

// Submodules.
mod access_underline;
mod button;
mod caption_button;
mod checkbox;
mod chip_flow;
mod chord_well;
mod flow;
mod focus_ring;
mod icon_button;
mod keycap;
mod mouse_chip;
mod screen_map;
mod seed_track;
mod slider;
mod segmented;
mod settings_link;
mod swatches;
mod switch;
mod text_edit;
#[cfg(test)]
mod text_edit_tests;
mod text_field;
mod text_keys;
mod text_menu;
mod text_pointer;
#[cfg(test)]
mod text_pointer_tests;
mod text_words;
mod toggle_tile;
mod wrap;

pub(super) use access_underline::draw_access_underline;
pub(super) use button::{
    BUTTON_HEIGHT, ButtonKind, ButtonState, SMALL_BUTTON_HEIGHT, button_width, draw_button,
};
pub(super) use caption_button::{CaptionButtonState, CaptionGlyph, draw_caption_button};
pub(super) use checkbox::{CHECKBOX_SIDE, draw_checkbox};
pub(super) use chip_flow::{CHIP_HEIGHT, CHIP_LINES, CHIP_TEXT_LINE, CHIP_WIDEST, ChipFlow, chip_flow};
pub(super) use chord_well::{WELL_HEIGHT, WellContent, draw_chord_well, well_width};
pub(super) use flow::{flow, widest_line};
pub(super) use focus_ring::draw_focus_ring;
pub(super) use icon_button::{
    PressLook, centred_box, control_plate, draw_icon_button, draw_link_row, draw_press_plate,
};
pub(super) use keycap::{ChipLook, Join, chip_chord, chip_joined, chord_width, draw_keycap, joined_width, keycap_width};
pub(super) use screen_map::{desktop_layout, edge_strip};
pub(super) use segmented::{
    SegmentedLook, draw_corner_ticks, draw_segmented, draw_toggles, segmented_size,
};
#[cfg(test)]
pub(super) use swatches::SWATCH_CELL_WIDTH;
pub(super) use swatches::{
    SWATCH_GAP, Swatch, SwatchFill, draw_swatches, swatch_cell_width, swatch_cells, swatches_size,
};
pub(super) use seed_track::{
    ChannelRange, SeedChannel, TrackLook, channel_values, colour_of, draw_seed_track, fraction_at,
    track_stops,
};
pub(super) use slider::{SliderLook, draw_slider, slider_track, slider_value_at};
pub(super) use settings_link::draw_settings_link;
pub(super) use switch::{SWITCH_HEIGHT, SWITCH_WIDTH, draw_switch};
pub(super) use text_edit::TextEdit;
pub(super) use text_field::{FIELD_HEIGHT, FieldLook, FieldShown, draw_text_field};
pub(super) use text_field::{draw_text_field_ending, field_text_box};
pub(super) use text_menu::{TextMenuRow, text_menu_rows};
pub(super) use text_keys::{
    ClipboardWish, TextApplied, TextCommand, first_line, pasted_line, text_command,
};
pub(super) use text_pointer::{FieldLayout, TextPointer, slid};
pub(super) use text_words::{cluster_end, cluster_start, word_start_after, word_start_before};
pub(super) use toggle_tile::{TileLook, draw_toggle_tile};
pub(super) use wrap::wrap;
