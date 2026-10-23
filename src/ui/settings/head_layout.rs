//! About's head, laid out: the logo, then the version beside it in the
//! heading style, over the page's first group. It is part of the page, so
//! scrolling and a search's landing count its height. The version is the
//! Version row's own value.

// -- Crate Imports --
use super::layout::{Block, ContentLayout, LayoutInput, rect};
use super::row_value::row_value;
use super::rows::RowId;

/// The logo's square box, the head's height.
pub(in crate::ui) const HEAD_LOGO: f32 = 48.0;
/// The gap under the head, before the first group.
const HEAD_GAP: f32 = 24.0;

/// About's head at `top`. Returns where the page goes on under it.
pub(in crate::ui) fn lay_out_head(layout: &mut ContentLayout, input: &LayoutInput<'_>, top: f32) -> f32 {
    let left = input.column_left;
    let bounds = rect(left, top, left + input.column_width, top + HEAD_LOGO);
    let version = row_value(RowId::Version, input.model, input.catalog);
    layout.blocks.push(Block::Head { bounds, version });
    top + HEAD_LOGO + HEAD_GAP
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::HEAD_LOGO;
    use crate::locale::Catalog;
    use crate::render::TextStyle;
    use crate::ui::settings::geometry::{PAGE_PADDING, Regions, SETTINGS_SIZE};
    use crate::ui::settings::layout::{Block, ContentLayout, LayoutInput, lay_out};
    use crate::ui::settings::pages::Page;
    use crate::ui::settings::rows::RowId;
    use crate::ui::settings::search::SearchHit;
    use crate::ui::settings::test_model::model;

    /// `page`, or the results of `search` over it, laid out in `catalog`'s
    /// words, each character 8 DIP wide.
    fn laid_out(page: Page, search: Option<(&str, &[SearchHit])>, catalog: &'static Catalog) -> ContentLayout {
        let measure = |text: &str, _: TextStyle| text.chars().count() as f32 * 8.0;
        let mut model = model();
        model.version = "1.0.0".to_owned();
        let regions = Regions::of(SETTINGS_SIZE);
        let input = LayoutInput {
            model: &model,
            page,
            search,
            column_left: regions.column_left,
            column_width: regions.column_width,
            confirming: None,
            sheet: None,
            note: None,
            recording: None,
            band_menu: false,
            screen: 0,
            measure: &measure,
            catalog,
        };
        lay_out(&input)
    }

    #[test]
    fn about_opens_with_its_head_and_counts_its_height() {
        let french = Catalog::bundled("fr").expect("the French catalog");
        for catalog in [Catalog::english(), french] {
            let about = laid_out(Page::About, None, catalog);
            let Some(Block::Head { bounds, version }) = about.blocks.first() else {
                panic!("About opens with its head: {:?}", about.blocks.first());
            };
            assert_eq!(version, "Hexway 1.0.0", "the Version row's own value");
            assert_eq!((bounds.top, bounds.height()), (PAGE_PADDING, HEAD_LOGO), "24 under the header, the logo's height");
            let group = about.blocks.iter().find_map(|block| match block {
                Block::Group { bounds, .. } => Some(*bounds),
                _ => None,
            });
            assert_eq!(group.map(|group| group.top), Some(PAGE_PADDING + 72.0), "24 over the first group");
            assert!(about.row(RowId::Language).is_some_and(|row| row.bounds.top > bounds.bottom));
            assert!(about.row(RowId::Version).is_some(), "the Version row stays, for search");
        }
    }

    #[test]
    fn only_about_has_the_head_and_never_under_a_search() {
        let english = Catalog::english();
        let heads = |layout: &ContentLayout| layout.blocks.iter().filter(|block| matches!(block, Block::Head { .. })).count();
        assert_eq!(heads(&laid_out(Page::About, None, english)), 1);
        assert_eq!(heads(&laid_out(Page::Appearance, None, english)), 0);
        assert_eq!(heads(&laid_out(Page::About, Some(("version", &[])), english)), 0, "results replace the page");
    }
}
