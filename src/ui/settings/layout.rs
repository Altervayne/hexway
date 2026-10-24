//! The content of a page, laid out: the save-refusal band, About's head, each
//! group's header and card, the one line a waiting group opens with, each row
//! in it, and the one sheet open, under its row or atop its group's card; the
//! page's name is the pinned header's. On the Screens page, a band over the
//! selected screen's rows names the screen they set up, and their cards carry
//! its rule. A search replaces the page with its results, by page. Positions
//! are in window DIPs across, and down from the top of the content, before it
//! scrolls. Measuring is injected, so the layout is tested without a device.

// -- Crate Imports --
use super::content::RowText;
use super::geometry::PAGE_PADDING;
use super::head_layout::lay_out_head;
use super::model::SettingsModel;
use super::pages::Page;
use super::results_layout::lay_out_results;
use super::row_layout::lay_out_row;
use super::rows::{RowId, RowSpec, page_rows};
use super::row_rule::{Reason, group_condition, row_shown};
use super::screen_rows::is_screen_row;
use super::search::SearchHit;
use super::sheet::{SHEET_GAP, SheetLayout, SheetOwner, group_owner, lay_out_sheet, sheet_of};
use crate::locale::{Catalog, TextKey};
use crate::render::{LogicalRect, TextStyle};
use crate::ui::controls::wrap;
use crate::ui::copy::Phrase;

pub(in crate::ui) const GROUP_HEIGHT: f32 = 32.0;
/// The line a waiting group's card opens with, at least, and where its words
/// begin past its hexagon.
const CONDITION_HEIGHT: f32 = 40.0;
pub(in crate::ui) const CONDITION_TEXT_LEFT: f32 = 36.0;
pub(in crate::ui) const GROUP_GAP: f32 = 16.0;
pub(in crate::ui) const BANNER_LINE: f32 = 16.0;

/// One laid-out row.
#[derive(Clone, Debug, PartialEq)]
pub(in crate::ui) struct RowLayout {
    pub(in crate::ui) spec: RowSpec,
    pub(in crate::ui) text: RowText,
    pub(in crate::ui) bounds: LogicalRect,
    /// The label's line; the help lines follow under it.
    pub(in crate::ui) label_box: LogicalRect,
    pub(in crate::ui) help_lines: Vec<String>,
    /// The refusal under the help, wrapped on a colour field's row.
    pub(in crate::ui) note_lines: Vec<String>,
    /// How many of the help lines are the note before the help.
    pub(in crate::ui) lead_lines: usize,
    pub(in crate::ui) control: LogicalRect,
    pub(in crate::ui) reset: Option<LogicalRect>,
    /// Whether a separator rule sits above it in its card.
    pub(in crate::ui) separated: bool,
}

/// One piece of laid-out content.
#[derive(Clone, Debug, PartialEq)]
pub(in crate::ui) enum Block {
    /// Saving is refused: the band at the top of every page.
    Banner {
        bounds: LogicalRect,
        lines: Vec<String>,
    },
    /// What the card under it waits on, atop the card: it opens with the
    /// row `row`.
    Condition {
        bounds: LogicalRect,
        row: RowId,
        reason: Reason,
        lines: Vec<String>,
    },
    /// A group's heading, with its info button when the group has a sheet.
    Group {
        bounds: LogicalRect,
        title: String,
        sheet: Option<SheetOwner>,
    },
    /// The sheet open under its row, or atop its group's card.
    Sheet(SheetLayout),
    /// The band over the selected screen's rows: which bar they set up.
    Scope {
        bounds: LogicalRect,
        lines: Vec<String>,
    },
    Card {
        bounds: LogicalRect,
        /// It holds rows about the selected screen alone, so it carries the
        /// scope band's rule.
        scope: bool,
    },
    /// The recessed well an open step's fields sit in, in the editor window.
    Well { bounds: LogicalRect },
    /// About's head: the logo, then the version.
    Head { bounds: LogicalRect, version: String },
    Row(RowLayout),
    /// A search result: the row it leads to.
    Result {
        bounds: LogicalRect,
        index: usize,
        hit: SearchHit,
    },
    /// A search that found nothing.
    Nothing {
        bounds: LogicalRect,
        text: String,
    },
}

/// What a page or a search lays out to.
#[derive(Clone, Debug, Default, PartialEq)]
pub(in crate::ui) struct ContentLayout {
    pub(in crate::ui) blocks: Vec<Block>,
    pub(in crate::ui) height: f32,
}

impl ContentLayout {
    /// The laid-out row `id`, if the content holds it.
    pub(in crate::ui) fn row(&self, id: RowId) -> Option<&RowLayout> {
        self.blocks.iter().find_map(|block| match block {
            Block::Row(row) if row.spec.id == id => Some(row),
            _ => None,
        })
    }
}

/// What the layout reads besides the model.
pub(in crate::ui) struct LayoutInput<'a> {
    pub(in crate::ui) model: &'a SettingsModel,
    pub(in crate::ui) page: Page,
    /// The search's results, while a search runs.
    pub(in crate::ui) search: Option<(&'a str, &'a [SearchHit])>,
    pub(in crate::ui) column_left: f32,
    pub(in crate::ui) column_width: f32,
    /// The row whose inline confirm is open, and a refusal shown under a row.
    pub(in crate::ui) confirming: Option<RowId>,
    pub(in crate::ui) note: Option<(RowId, &'a Phrase)>,
    /// The row whose shortcut is being recorded.
    pub(in crate::ui) recording: Option<RowId>,
    /// Whether the side panel list's "+ Add" menu is open.
    pub(in crate::ui) band_menu: bool,
    /// The screen the Screens page sets up, by its place in the model.
    pub(in crate::ui) screen: usize,
    /// The sheet open, by whose button opened it.
    pub(in crate::ui) sheet: Option<SheetOwner>,
    pub(in crate::ui) measure: &'a dyn Fn(&str, TextStyle) -> f32,
    pub(in crate::ui) catalog: &'a Catalog,
}

/// Lay out the content `input` describes.
pub(in crate::ui) fn lay_out(input: &LayoutInput<'_>) -> ContentLayout {
    let mut layout = ContentLayout::default();
    let left = input.column_left;
    let right = left + input.column_width;
    let mut y = PAGE_PADDING;
    if let Some(refusal) = &input.model.save_refusal {
        let measure = |text: &str| (input.measure)(text, TextStyle::Caption);
        let lines = wrap(
            &measure,
            &refusal.render(input.catalog),
            (input.column_width - 48.0).max(80.0),
        );
        let height = (16.0 + lines.len() as f32 * BANNER_LINE).max(40.0);
        layout.blocks.push(Block::Banner {
            bounds: rect(left, y, right, y + height),
            lines,
        });
        y += height + 16.0;
    }
    y = match input.search {
        Some((query, hits)) => lay_out_results(&mut layout, input, query, hits, y),
        None if input.page == Page::About => {
            let below = lay_out_head(&mut layout, input, y);
            lay_out_page(&mut layout, input, below)
        }
        None => lay_out_page(&mut layout, input, y),
    };
    layout.height = y + PAGE_PADDING;
    layout
}

/// A page's groups and rows.
fn lay_out_page(layout: &mut ContentLayout, input: &LayoutInput<'_>, mut y: f32) -> f32 {
    let mut specs: Vec<RowSpec> = match input.page {
        Page::Record => return super::record::lay_out_record(layout, input, y),
        Page::Commands => super::editor::list_rows(&input.model.editor),
        page => page_rows(page)
            .iter()
            .filter(|spec| row_shown(input.model, input.page, input.screen, spec.id))
            .copied()
            .collect(),
    };
    specs = super::colours::with_model_rows(input.page, input.model, specs);
    let mut group: Option<TextKey> = None;
    let mut card_top = y;
    let mut first = true;
    let mut scoped = false;
    for spec in specs {
        if group != Some(spec.group) {
            if group.is_some() {
                close_card(layout, input, card_top, y);
                y += GROUP_GAP;
            }
            if !scoped && is_screen_row(spec.id) {
                y = super::scope_layout::lay_out_scope(layout, input, y) + GROUP_GAP;
                scoped = true;
            }
            group = Some(spec.group);
            let bounds = rect(input.column_left, y, input.column_left + input.column_width, y + GROUP_HEIGHT);
            let title = input.catalog.text(spec.group).to_owned();
            layout.blocks.push(Block::Group { bounds, title, sheet: group_owner(spec.group) });
            y += GROUP_HEIGHT;
            card_top = y;
            first = true;
            if let Some(owner) = group_owner(spec.group).filter(|owner| input.sheet == Some(*owner)) {
                y = push_sheet(layout, input, owner, y + SHEET_GAP);
            }
            if let Some(reason) = group_condition(input.model, input.page, spec.id) {
                y = lay_out_condition(layout, input, (spec.id, reason), y);
            }
        }
        let row = lay_out_row(input, spec, y, !first);
        y = row.bounds.bottom;
        layout.blocks.push(Block::Row(row));
        first = false;
        if input.sheet == Some(SheetOwner::Row(spec.id)) {
            y = push_sheet(layout, input, SheetOwner::Row(spec.id), y);
        }
    }
    if group.is_some() {
        close_card(layout, input, card_top, y);
    }
    y
}

/// The sheet `owner` opens, its top at `top`. Returns where the card goes on
/// under it.
fn push_sheet(layout: &mut ContentLayout, input: &LayoutInput<'_>, owner: SheetOwner, top: f32) -> f32 {
    let Some(sheet) = sheet_of(owner) else {
        return top;
    };
    let right = input.column_left + input.column_width;
    let laid = lay_out_sheet((owner, sheet), (input.column_left, right, top), input.measure, input.catalog);
    let bottom = laid.bounds.bottom + SHEET_GAP;
    layout.blocks.push(Block::Sheet(laid));
    bottom
}

/// A waiting card's opening line at `top`, its words wrapped short of the
/// hexagon before them and the link after them. Returns its bottom.
fn lay_out_condition(
    layout: &mut ContentLayout,
    input: &LayoutInput<'_>,
    (row, reason): (RowId, Reason),
    top: f32,
) -> f32 {
    let caption = |text: &str| (input.measure)(text, TextStyle::Caption);
    let link = reason.link.map_or(0.0, |page| caption(input.catalog.text(page.name())).ceil() + 24.0);
    let room = input.column_width - CONDITION_TEXT_LEFT - link - 12.0;
    let lines = wrap(&caption, input.catalog.text(reason.text), room.max(80.0));
    let height = (24.0 + lines.len() as f32 * BANNER_LINE).max(CONDITION_HEIGHT);
    let bounds = rect(input.column_left, top, input.column_left + input.column_width, top + height);
    layout.blocks.push(Block::Condition { bounds, row, reason, lines });
    top + height
}

/// Put the card behind the rows from `top` to `bottom`, under them in
/// drawing order.
pub(in crate::ui) fn close_card(
    layout: &mut ContentLayout,
    input: &LayoutInput<'_>,
    top: f32,
    bottom: f32,
) {
    let first_row = layout
        .blocks
        .iter()
        .rposition(|block| matches!(block, Block::Group { .. }))
        .map_or(0, |index| index + 1);
    let scope = layout.blocks[first_row..]
        .iter()
        .any(|block| matches!(block, Block::Row(row) if is_screen_row(row.spec.id)));
    let bounds = rect(input.column_left, top, input.column_left + input.column_width, bottom);
    layout.blocks.insert(first_row, Block::Card { bounds, scope });
}

pub(in crate::ui) fn rect(left: f32, top: f32, right: f32, bottom: f32) -> LogicalRect {
    LogicalRect {
        left,
        top,
        right,
        bottom,
    }
}
