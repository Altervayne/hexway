//! One row laid out: its control beside its text, right-aligned, or under
//! it when the text would be left too narrow. A help line is never wider
//! than 400, whatever room the row has. The reset cell's room is kept
//! whether or not it shows, so its coming and going never moves the control
//! under the pointer; a control too wide for the row wraps inside it. A note
//! before the help wraps short of the action that ends it. A colour field
//! keeps the room of its longest refusal in the language shown, wrapped,
//! and of the remedy line under it, whether or not one shows, so a refusal
//! never moves the field being typed in.

// Submodules.
#[cfg(test)]
mod card_fit_tests;

// -- Crate Imports --
use super::content::{may_reset, row_text};
use super::control_size::control_size;
use super::copy;
use super::inline_confirm::confirm_height;
use super::layout::{LayoutInput, RowLayout, rect};
use super::colours::refusals_of;
use super::rows::{Control, RowId, RowSpec};
use crate::render::TextStyle;
use crate::ui::controls::wrap;

const ROW_PADDING_Y: f32 = 10.0;
const ROW_PADDING_X: f32 = 16.0;
pub(in crate::ui) const ROW_MINIMUM: f32 = 56.0;
const LABEL_LINE: f32 = 20.0;
/// The room between the label and the first help line.
pub(in crate::ui) const HELP_GAP: f32 = 4.0;
const HELP_LINE: f32 = 16.0;
/// The widest a help line runs, whatever the row's room.
pub(in crate::ui) const HELP_WIDEST: f32 = 400.0;
pub(in crate::ui) const NOTE_LINE: f32 = 20.0;
/// The room a note's glyph keeps before its words.
pub(in crate::ui) const NOTE_INSET: f32 = 18.0;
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
    if spec.control == Control::Ring {
        return super::ring_page::lay_out_card(input, spec, top);
    }
    let measure = input.measure;
    let left = input.column_left;
    let right = left + input.column_width;
    let mut text = row_text(
        input.model,
        spec,
        input.note,
        (input.recording == Some(spec.id), input.page, input.screen),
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
    let help_width = match (text.locked(), text.waits) {
        (true, _) => text_width - LOCK_GLYPH_ROOM - LOCK_OPEN_ROOM,
        // A reason starts after its hexagon and ends with its link.
        (false, Some(waits)) => {
            let link = waits.link.map_or(0.0, |page| caption(input.catalog.text(input.model.modules.link_name(page))).ceil() + 20.0);
            (text_width - LOCK_GLYPH_ROOM - link).min(HELP_WIDEST)
        }
        (false, None) if super::update_page::check_failed(input.model, spec.id) => {
            (text_width - super::update_page::MARK_ROOM).min(HELP_WIDEST)
        }
        (false, None) => text_width.min(HELP_WIDEST),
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
        text_height += HELP_GAP + help_lines.len() as f32 * HELP_LINE;
    }
    if let Some(status) = text.status.as_mut() {
        super::shortcut_list::wrap_status(status, help_width, &caption);
        text_height += HELP_GAP + status.lines.len() as f32 * HELP_LINE;
    }
    let note_width = (text_width - NOTE_INSET).max(80.0);
    let note_lines = match &text.note {
        Some(note) if keeps_note_room(spec) => wrap(&caption, note, note_width),
        Some(note) => vec![note.clone()],
        None => Vec::new(),
    };
    let note_room = if keeps_note_room(spec) {
        let (refusals, remedy) = refusals_of(spec.id);
        let longest = refusals
            .iter()
            .map(|key| wrap(&caption, input.catalog.text(*key), note_width).len())
            .chain([note_lines.len(), 1])
            .max()
            .unwrap_or(1);
        longest + usize::from(remedy)
    } else {
        note_lines.len()
    };
    text_height += note_room as f32 * NOTE_LINE;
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
        note_lines,
        lead_lines,
        bounds: rect(left, top, right, top + height),
        control: control_box,
        reset,
        separated,
        text,
    }
}

/// Whether `spec` is a colour field, which keeps its refusals' room and
/// draws its remedy under the note.
pub(in crate::ui) fn keeps_note_room(spec: RowSpec) -> bool {
    spec.control == Control::HexField || matches!(spec.id, RowId::Seed(_))
}

/// The room a note's action keeps at the end of its last line: the gap
/// before it and its plate.
pub(in crate::ui) fn lead_action_room(input: &LayoutInput<'_>) -> f32 {
    let action = (input.measure)(input.catalog.text(copy::PAGE_SCREENS), TextStyle::Caption);
    8.0 + action.ceil() + 12.0
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::{HELP_WIDEST, lay_out_row};
    use crate::locale::Catalog;
    use crate::render::TextStyle;
    use crate::ui::controls::wrap;
    use crate::ui::settings::geometry::{Regions, SETTINGS_SIZE};
    use crate::ui::settings::layout::LayoutInput;
    use crate::ui::settings::page_words::row_help;
    use crate::ui::settings::pages::Page;
    use crate::ui::settings::rows::{RowId, spec_of};
    use crate::ui::settings::test_model::model;

    #[test]
    fn a_help_wraps_at_400_however_wide_its_row() {
        let measure = |text: &str, _: TextStyle| text.chars().count() as f32 * 10.0;
        let caption = |text: &str| measure(text, TextStyle::Caption);
        let model = model();
        let regions = Regions::of(SETTINGS_SIZE);
        let english = Catalog::english();
        let input = LayoutInput {
            model: &model,
            page: Page::Colours,
            search: None,
            column_left: regions.column_left,
            column_width: regions.column_width,
            confirming: None,
            sheet: None,
            note: None,
            recording: None,
            band_menu: false,
            screen: 0,
            measure: &measure,
            catalog: english,
        };
        let spec = spec_of(RowId::ThemePreview).expect("a row");
        let help = row_help(&spec, english).expect("a help");
        let row = lay_out_row(&input, spec, 0.0, false);
        assert!(row.label_box.width() > HELP_WIDEST && caption(&help) > HELP_WIDEST, "a wide row, a long help");
        assert!(wrap(&caption, &help, row.label_box.width()).len() < row.help_lines.len());
        assert_eq!(row.help_lines, wrap(&caption, &help, HELP_WIDEST));
    }
}
