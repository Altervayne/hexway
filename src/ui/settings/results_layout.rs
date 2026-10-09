//! A search's results, laid out: a group per page in page order, a result
//! row per setting found, or one line saying nothing matched.

// -- Crate Imports --
use super::copy;
use super::layout::{Block, ContentLayout, GROUP_GAP, GROUP_HEIGHT, LayoutInput, close_card, rect};
use super::pages::Page;
use super::row_layout::ROW_MINIMUM;
use super::search::SearchHit;
use crate::ui::copy::fill;

/// A search's results, grouped by page.
pub(in crate::ui) fn lay_out_results(
    layout: &mut ContentLayout,
    input: &LayoutInput<'_>,
    query: &str,
    hits: &[SearchHit],
    mut y: f32,
) -> f32 {
    let left = input.column_left;
    let right = left + input.column_width;
    if hits.is_empty() {
        layout.blocks.push(Block::Nothing {
            bounds: rect(left, y, right, y + 20.0),
            text: fill(copy::NOTHING_MATCHES, &[("query", query.trim())]),
        });
        return y + 20.0;
    }
    let mut page: Option<Page> = None;
    let mut card_top = y;
    for (index, hit) in hits.iter().enumerate() {
        if page != Some(hit.page) {
            if page.is_some() {
                close_card(layout, input, card_top, y);
                y += GROUP_GAP;
            }
            page = Some(hit.page);
            layout.blocks.push(Block::Group {
                bounds: rect(left, y, right, y + GROUP_HEIGHT),
                title: hit.page.name().to_owned(),
            });
            y += GROUP_HEIGHT;
            card_top = y;
        }
        layout.blocks.push(Block::Result {
            bounds: rect(left, y, right, y + ROW_MINIMUM),
            index,
            hit: hit.clone(),
        });
        y += ROW_MINIMUM;
    }
    close_card(layout, input, card_top, y);
    y
}
