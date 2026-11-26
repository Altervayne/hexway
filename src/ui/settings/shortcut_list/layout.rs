//! The Keyboard page laid out: the intro line, the search field with Find by
//! keys and the filter, the line that says what a pressed chord found, then
//! each group's heading and card of rows (a fixed key's rows after a small
//! label saying when it is heard), or one calm line when nothing is left to
//! show. A rebindable shortcut's row is the settings' own row; a fixed key's
//! is a row of this list. Positions are in window DIPs across and down from
//! the top of the content.

// -- Crate Imports --
use super::entry::{Entry, entries, heading_of, spec_for};
use super::line::ListGroup;
use super::search::visible;
use super::state::{Filter, Find, ListState};
use crate::render::{LogicalRect, TextStyle};
use crate::ui::controls::{segmented_size, wrap};
use crate::ui::settings::copy;
use crate::ui::settings::layout::{Block, ContentLayout, GROUP_GAP, GROUP_HEIGHT, LayoutInput, close_card, rect};
use crate::ui::settings::pages::Page;
use crate::ui::settings::row_layout::lay_out_row;
use crate::ui::settings::row_rule::row_shown;
use crate::ui::settings::rows::{RowId, RowSpec, page_rows};

/// The widest the intro runs.
const INTRO_WIDEST: f32 = 520.0;
const LINE: f32 = 16.0;
const CONTROL_HEIGHT: f32 = 32.0;
const FIELD_LEAST: f32 = 160.0;
const GAP: f32 = 8.0;
const SUB_HEIGHT: f32 = 32.0;
const NOTE_HEIGHT: f32 = 36.0;

/// A piece of the list that is not a row.
#[derive(Clone, Debug, PartialEq)]
pub(in crate::ui) enum ListBlock {
    Intro { bounds: LogicalRect, lines: Vec<String> },
    Tools(Tools),
    /// What a pressed chord found, with its Clear.
    Note { bounds: LogicalRect, text: String, detail: Option<String>, clear: LogicalRect },
    /// The small label before a group's fixed keys.
    Sub { bounds: LogicalRect, text: String },
    /// Nothing is left to show, and why.
    Empty { bounds: LogicalRect, title: String, detail: Option<String>, clear: Option<LogicalRect> },
}

/// The search field, Find by keys and the filter.
#[derive(Clone, Debug, PartialEq)]
pub(in crate::ui) struct Tools {
    pub(in crate::ui) bounds: LogicalRect,
    pub(in crate::ui) field: LogicalRect,
    pub(in crate::ui) find: LogicalRect,
    pub(in crate::ui) filter: LogicalRect,
    /// The field's own Clear, while it holds words or a result.
    pub(in crate::ui) clear: Option<LogicalRect>,
}

impl ListBlock {
    pub(in crate::ui) fn bounds(&self) -> LogicalRect {
        match self {
            ListBlock::Intro { bounds, .. }
            | ListBlock::Note { bounds, .. }
            | ListBlock::Sub { bounds, .. }
            | ListBlock::Empty { bounds, .. } => *bounds,
            ListBlock::Tools(tools) => tools.bounds,
        }
    }
}

/// The page from `y` down. Returns where it ends, and the rows the page
/// keeps below the list.
pub(in crate::ui) fn lay_out_list(
    layout: &mut ContentLayout,
    input: &LayoutInput<'_>,
    top: f32,
) -> (f32, Vec<RowSpec>) {
    let end = lay_out_shortcuts(layout, input, top);
    let kept = kept_rows(input);
    (if kept.is_empty() { end } else { end + GROUP_GAP }, kept)
}

/// The rows the page keeps below the list while nothing narrows it: the
/// Windows key's switches, which the Windows taskbar page shows too, and the
/// note that says where a hive's shortcut will show while there is no hive.
fn kept_rows(input: &LayoutInput<'_>) -> Vec<RowSpec> {
    if input.model.shortcuts.view != ListState::default() {
        return Vec::new();
    }
    let kept = [RowId::WinKeyStart, RowId::WinKeyShortcuts, RowId::LeaveWinKeyTo, RowId::HiveHotkeysEmpty];
    page_rows(Page::Keyboard)
        .iter()
        .filter(|spec| kept.contains(&spec.id) && row_shown(input.model, Page::Keyboard, input.screen, spec.id))
        .copied()
        .collect()
}

fn lay_out_shortcuts(layout: &mut ContentLayout, input: &LayoutInput<'_>, mut y: f32) -> f32 {
    let (model, catalog) = (input.model, input.catalog);
    let state = &model.shortcuts.view;
    let (left, right) = (input.column_left, input.column_left + input.column_width);
    let caption = |text: &str| (input.measure)(text, TextStyle::Caption);
    let lines = wrap(&caption, catalog.text(copy::SHORTCUT_INTRO), input.column_width.min(INTRO_WIDEST));
    let height = lines.len() as f32 * LINE;
    layout.blocks.push(Block::Shortcuts(ListBlock::Intro { bounds: rect(left, y, right, y + height), lines }));
    y += height + 12.0;
    let (tools, below) = lay_out_tools(input, y);
    layout.blocks.push(Block::Shortcuts(ListBlock::Tools(tools)));
    y = below + 12.0;
    let all = entries(model, catalog);
    let shown = visible(&all, state, catalog);
    if let Find::Pressed(chord) = state.find {
        let named = super::keys::chord_text(&chord, catalog);
        let (text, detail) = if shown.is_empty() {
            let note = catalog.text(copy::SHORTCUT_NOTHING_USES_NOTE).to_owned();
            (catalog.fill(copy::SHORTCUT_NOTHING_USES, [&named]), Some(note))
        } else {
            (catalog.fill(copy::SHORTCUT_SHOWING_FOR, [&named]), None)
        };
        let bounds = rect(left, y, right, y + NOTE_HEIGHT);
        let clear = rect(right - 12.0 - action_width(input), y, right - 12.0, y + NOTE_HEIGHT);
        layout.blocks.push(Block::Shortcuts(ListBlock::Note { bounds, text, detail, clear }));
        y += NOTE_HEIGHT + GAP;
    }
    if shown.is_empty() {
        return lay_out_empty(layout, input, y);
    }
    for group in ListGroup::ALL {
        let members: Vec<&Entry> = shown.iter().copied().filter(|entry| entry.group == group).collect();
        if members.is_empty() {
            continue;
        }
        let title = catalog.text(heading_of(group)).to_owned();
        let bounds = rect(left, y, right, y + GROUP_HEIGHT);
        layout.blocks.push(Block::Group { bounds, title, sheet: None, logo: None });
        y += GROUP_HEIGHT;
        let card_top = y;
        let mut first = true;
        let mut labelled = false;
        let ordered = members.iter().filter(|entry| !entry.open).chain(members.iter().filter(|entry| entry.open));
        for entry in ordered {
            if entry.open && !labelled {
                labelled = true;
                if let Some(label) = sub_label(group) {
                    let bounds = rect(left, y, right, y + SUB_HEIGHT);
                    let text = catalog.text(label).to_owned();
                    layout.blocks.push(Block::Shortcuts(ListBlock::Sub { bounds, text }));
                    y += SUB_HEIGHT;
                    first = true;
                }
            }
            let row = lay_out_row(input, spec_for(model, entry.index), y, !first);
            y = row.bounds.bottom;
            layout.blocks.push(Block::Row(row));
            first = false;
        }
        close_card(layout, input, card_top, y);
        y += GROUP_GAP;
    }
    y - GROUP_GAP
}

/// What a group's fixed keys are listed under.
fn sub_label(group: ListGroup) -> Option<crate::locale::TextKey> {
    match group {
        ListGroup::Start => Some(copy::WHILE_START_IS_OPEN),
        ListGroup::Converter => Some(copy::WHILE_THE_CONVERTER_IS_OPEN),
        ListGroup::Hexspan | ListGroup::Hexpick | ListGroup::Hexsnap => Some(copy::WHILE_THE_TOOL_IS_OPEN),
        _ => None,
    }
}

/// The room a text action takes.
fn action_width(input: &LayoutInput<'_>) -> f32 {
    (input.measure)(input.catalog.text(copy::CLEAR), TextStyle::Caption).ceil() + 8.0
}

/// The tools from `top`. Returns them and their bottom.
fn lay_out_tools(input: &LayoutInput<'_>, top: f32) -> (Tools, f32) {
    let (left, right) = (input.column_left, input.column_left + input.column_width);
    let catalog = input.catalog;
    let body = |text: &str| (input.measure)(text, TextStyle::Body);
    let labels: Vec<f32> = copy::SHORTCUT_FILTERS.iter().map(|key| body(catalog.text(*key))).collect();
    let (filter_width, filter_height) = segmented_size(&labels, input.column_width);
    let find_width = ((input.measure)(catalog.text(copy::SHORTCUT_FIND_BY_KEYS), TextStyle::Caption) + 36.0).ceil();
    let one_line = FIELD_LEAST + GAP + find_width + 12.0 + filter_width <= input.column_width;
    let row = |top: f32| (top, top + CONTROL_HEIGHT);
    let (field_top, field_bottom) = row(top);
    let (filter_left, filter_top, bottom) = if one_line {
        (right - filter_width, field_top, field_bottom)
    } else {
        (left, field_bottom + GAP, field_bottom + GAP + filter_height)
    };
    let group_right = if one_line { filter_left - 12.0 } else { right };
    let find = rect(group_right - find_width, field_top, group_right, field_bottom);
    let field = rect(left, field_top, find.left - GAP, field_bottom);
    let filter = rect(filter_left, filter_top, filter_left + filter_width, filter_top + filter_height);
    let state = &input.model.shortcuts.view;
    let clear = (!state.query.is_empty() || state.find != Find::Idle).then(|| {
        let center = (field.top + field.bottom) / 2.0;
        rect(field.right - 26.0, center - 10.0, field.right - 6.0, center + 10.0)
    });
    (Tools { bounds: rect(left, top, right, bottom), field, find, filter, clear }, bottom)
}

/// The one calm line that stands for an empty list.
fn lay_out_empty(layout: &mut ContentLayout, input: &LayoutInput<'_>, top: f32) -> f32 {
    let (model, catalog) = (input.model, input.catalog);
    let state = &model.shortcuts.view;
    let (left, right) = (input.column_left, input.column_left + input.column_width);
    let attention = state.filter == Filter::NeedsAttention && state.query.trim().is_empty();
    // A pressed chord that nothing uses is said by the note above.
    if matches!(state.find, Find::Pressed(_)) || model.shortcuts.lines.is_empty() {
        return top;
    }
    let (title, detail, button) = if attention {
        (
            catalog.text(copy::SHORTCUT_NOTHING_ATTENTION).to_owned(),
            Some(catalog.text(copy::SHORTCUT_NOTHING_ATTENTION_NOTE).to_owned()),
            false,
        )
    } else {
        (catalog.fill(copy::SHORTCUT_NO_MATCH, [state.query.trim()]), None, true)
    };
    let mut bottom = top + 24.0 + 20.0;
    if detail.is_some() {
        bottom += LINE + 4.0;
    }
    let clear = button.then(|| {
        let width = action_width(input) + 16.0;
        let button_top = bottom + 8.0;
        bottom = button_top + 24.0;
        rect(left, button_top, left + width, button_top + 24.0)
    });
    let bounds = rect(left, top, right, bottom + 24.0);
    layout.blocks.push(Block::Shortcuts(ListBlock::Empty { bounds, title, detail, clear }));
    bounds.bottom
}
