//! The editor window's content, laid out: its rows in cards under their
//! groups' headings, the running line, "Make it a routine" and Delete each
//! a card of their own with no heading; a step's row with its number's badge
//! before its words; the open step's fields in a recessed well, under the
//! small headings of their groups; a paused step's answers close under its
//! row.

// -- Crate Imports --
use super::super::editor::hive_editor::record_rows as hive_rows;
use super::super::editor::{BADGE_ROOM, EditorRow, RecordOpen, record_rows};
use super::super::layout::{Block, ContentLayout, GROUP_GAP, GROUP_HEIGHT, LayoutInput, RowLayout, rect};
use super::super::row_layout::lay_out_row;
use super::super::rows::{RowId, RowSpec};
use crate::locale::TextKey;
use crate::render::LogicalRect;
use crate::ui::controls::SMALL_BUTTON_HEIGHT;

/// The well's inset from its card's sides, the room under it, and a small
/// heading's height inside it.
const WELL_INSET: f32 = 16.0;
const WELL_FOOT: f32 = 12.0;
const SUBHEAD_HEIGHT: f32 = 32.0;
/// A paused step's answers: their inset past the badge, and the room under
/// them.
const PAUSE_INSET: f32 = 52.0;
const PAUSE_FOOT: f32 = 12.0;

/// Whether row `id` is a card of its own, with no heading.
fn headless(id: RowId) -> bool {
    matches!(
        id,
        RowId::Editor(EditorRow::Running | EditorRow::Delete | EditorRow::MakeRoutine | EditorRow::Gone)
            | RowId::HiveDelete
            | RowId::HiveGone
    )
}

/// Whether row `id` sits in the open step's well: its fields, the lists
/// under them, its actions, and a step being made after it.
fn in_well(id: RowId, after_a_step: bool) -> bool {
    match id {
        RowId::Editor(
            EditorRow::WhatItDoes(_)
            | EditorRow::ItsWindow(_)
            | EditorRow::StepField(..)
            | EditorRow::Apps(Some(_))
            | EditorRow::Windows(_)
            | EditorRow::StepActions(_)
            | EditorRow::AfterChips(_),
        ) => true,
        RowId::Editor(EditorRow::Draft | EditorRow::DraftApps) => after_a_step,
        _ => false,
    }
}

/// The editor window's content from `top`; returns where it ends.
pub(in crate::ui) fn lay_out_record(layout: &mut ContentLayout, input: &LayoutInput<'_>, mut y: f32) -> f32 {
    let editor = &input.model.editor;
    let specs: Vec<RowSpec> = match editor.view.window {
        Some(RecordOpen::Hive(_)) => hive_rows(input.model),
        _ => record_rows(editor),
    };
    let after_a_step = editor.view.insert_after.is_some();
    let mut group: Option<(TextKey, bool)> = None;
    let (mut card_top, mut card_at) = (y, layout.blocks.len());
    let mut first = true;
    let mut well: Option<(f32, usize)> = None;
    for spec in specs {
        let headless = headless(spec.id);
        if group != Some((spec.group, headless)) {
            if group.is_some() {
                y = close_well(layout, input, &mut well, y);
                close_card(layout, input, (card_top, card_at), y);
                y += GROUP_GAP;
            }
            group = Some((spec.group, headless));
            if !headless {
                let bounds = rect(input.column_left, y, input.column_left + input.column_width, y + GROUP_HEIGHT);
                let title = input.catalog.text(spec.group).to_owned();
                layout.blocks.push(Block::Group { bounds, title, sheet: None, logo: None });
                y += GROUP_HEIGHT;
            }
            (card_top, card_at) = (y, layout.blocks.len());
            first = true;
        }
        let welled = in_well(spec.id, after_a_step);
        if !welled {
            y = close_well(layout, input, &mut well, y);
        } else if well.is_none() {
            well = Some((y, layout.blocks.len()));
            first = true;
        }
        let row = lay_out_record_row(input, spec, y, (!first, welled));
        y = row.bounds.bottom;
        layout.blocks.push(Block::Row(row));
        first = false;
    }
    if group.is_some() {
        y = close_well(layout, input, &mut well, y);
        close_card(layout, input, (card_top, card_at), y);
    }
    y
}

/// One row of the editor window at `top`: a step's row past its badge, a
/// small heading, a paused step's answers, a row in the well inset.
fn lay_out_record_row(input: &LayoutInput<'_>, spec: RowSpec, top: f32, (separated, welled): (bool, bool)) -> RowLayout {
    let inset = |by: f32| LayoutInput {
        column_left: input.column_left + by,
        column_width: input.column_width - by * if welled { 2.0 } else { 1.0 },
        ..*input
    };
    match spec.id {
        RowId::Editor(EditorRow::Step(_)) => {
            let mut row = lay_out_row(&inset(BADGE_ROOM), spec, top, separated);
            row.bounds.left = input.column_left;
            row
        }
        RowId::Editor(EditorRow::WhatItDoes(_) | EditorRow::ItsWindow(_)) => {
            let mut row = lay_out_row(&inset(WELL_INSET), spec, top, separated);
            row.bounds.bottom = top + SUBHEAD_HEIGHT;
            row.label_box = LogicalRect {
                top: top + 6.0,
                bottom: top + 26.0,
                left: row.bounds.left + 12.0,
                ..row.label_box
            };
            row.help_lines.clear();
            row
        }
        RowId::Editor(EditorRow::Pause(_)) => {
            let mut row = lay_out_row(input, spec, top, false);
            let left = input.column_left + PAUSE_INSET;
            row.bounds.bottom = top + SMALL_BUTTON_HEIGHT + PAUSE_FOOT;
            row.control = rect(left, top, input.column_left + input.column_width - 16.0, top + SMALL_BUTTON_HEIGHT);
            row
        }
        _ if welled => lay_out_row(&inset(WELL_INSET), spec, top, separated),
        _ => lay_out_row(input, spec, top, separated),
    }
}

/// End the open well at `bottom`, behind its rows; returns where the card
/// goes on under it.
fn close_well(layout: &mut ContentLayout, input: &LayoutInput<'_>, well: &mut Option<(f32, usize)>, bottom: f32) -> f32 {
    let Some((top, at)) = well.take() else {
        return bottom;
    };
    let bounds = rect(
        input.column_left + WELL_INSET,
        top,
        input.column_left + input.column_width - WELL_INSET,
        bottom,
    );
    layout.blocks.insert(at, Block::Well { bounds });
    bottom + WELL_FOOT
}

/// Put the card behind the rows from `top` to `bottom`, whose blocks begin
/// at `at`.
fn close_card(layout: &mut ContentLayout, input: &LayoutInput<'_>, (top, at): (f32, usize), bottom: f32) {
    let bounds = rect(input.column_left, top, input.column_left + input.column_width, bottom);
    layout.blocks.insert(at, Block::Card { bounds, scope: false });
}
