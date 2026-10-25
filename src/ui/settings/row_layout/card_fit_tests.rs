//! Every page drawn on a real device off screen, in English and French, at
//! the window's least, default and wide widths: each part that answers the
//! pointer in a card lies inside that card, and every other part of the
//! content inside the column. The side panel's list is drawn with each of
//! its lines focused in turn, its tools showing.

// -- Std Imports --
use std::time::Instant;

// -- Crate Imports --
use crate::config::{BandEntry, BarStyle, SideItem};
use crate::locale::Catalog;
use crate::render::theme::Palette;
use crate::render::{LayerPainter, LogicalRect, LogicalSize, RenderDevice};
use crate::ui::settings::band_model::{BandChoice, band_lines};
use crate::ui::settings::layout::Block;
use crate::ui::settings::pages::Page;
use crate::ui::settings::target::Target;
use crate::ui::settings::test_model::model;
use crate::ui::settings::{SETTINGS_MINIMUM_SIZE, SETTINGS_SIZE, SettingsPainter, SettingsView};

/// Tall enough that every page's rows draw at once.
const TALL: f32 = 4000.0;

/// A side panel with a line of every kind: an action, a divider, an icon row
/// with its icons, and an empty one.
fn side_items() -> Vec<SideItem> {
    let builtin = |token: &str| BandEntry::Builtin(token.to_owned());
    vec![
        SideItem::Action(builtin("lock")),
        SideItem::Divider,
        SideItem::Icons(vec![builtin("snip"), builtin("settings")]),
        SideItem::Icons(Vec::new()),
    ]
}

fn view(catalog: &'static Catalog, width: f32) -> SettingsView {
    let mut model = model();
    let items = side_items();
    let chip = |entry: &BandEntry| BandChoice {
        entry: entry.clone(),
        copy_label: None,
        label: entry.text(),
        item: None,
    };
    model.band = band_lines(&items, &chip);
    model.settings.start_side_items = items;
    let mut view = SettingsView::new(model, BarStyle::Premium, catalog);
    view.set_size(LogicalSize { width, height: TALL });
    view
}

fn draw(device: &RenderDevice, view: &mut SettingsView) {
    let palette = Palette::CORRIDOR;
    device
        .draw_pixels(960, 96, |context| SettingsPainter { view, palette: &palette }.paint_base(context))
        .expect("drawn");
}

/// Whether `target` is a part of the page's content, not of the window's
/// frame.
fn in_content(target: Target) -> bool {
    !matches!(
        target,
        Target::Caption(_)
            | Target::Back
            | Target::Undo
            | Target::Redo
            | Target::Search
            | Target::Nav(_)
            | Target::Crumb(_)
            | Target::TrialKeep
            | Target::StatusAction
            | Target::HeaderAction
            | Target::Done
            | Target::Scrollbar
            | Target::GuardKeep
            | Target::GuardRevert
    )
}

/// The parts drawn that leave their card, or the column outside a card.
fn strays(view: &SettingsView) -> Vec<(Target, LogicalRect)> {
    let regions = view.regions();
    let column = (regions.column_left, regions.column_left + regions.column_width);
    let cards: Vec<LogicalRect> = view
        .layout
        .blocks
        .iter()
        .filter_map(|block| match block {
            Block::Card { bounds, .. } => Some(*bounds),
            _ => None,
        })
        .collect();
    let by = regions.viewport.top - view.scroll;
    view.hits
        .iter()
        .filter(|(_, target)| in_content(*target))
        .filter(|(part, _)| {
            let middle = (part.top + part.bottom) / 2.0 - by;
            let (left, right) = cards
                .iter()
                .find(|card| card.top <= middle && middle <= card.bottom)
                .map_or(column, |card| (card.left, card.right));
            part.left < left || part.right > right
        })
        .map(|(part, target)| (*target, *part))
        .collect()
}

#[test]
fn every_part_of_every_page_stays_in_its_card_in_english_and_french_narrow_and_wide() {
    let device = RenderDevice::new().expect("a render device");
    for tag in ["en", "fr"] {
        let catalog = Catalog::bundled(tag).expect("a bundled catalog");
        for width in [SETTINGS_MINIMUM_SIZE.width, SETTINGS_SIZE.width, 1300.0, 1900.0] {
            for page in Page::ALL {
                let mut view = view(catalog, width);
                view.activate(Target::Nav(page), Instant::now());
                draw(&device, &mut view);
                assert_eq!(strays(&view), [], "{page:?} in {tag} at {width}");
            }
        }
    }
}

#[test]
fn the_side_panel_list_keeps_each_focused_line_s_tools_in_its_card() {
    let device = RenderDevice::new().expect("a render device");
    for tag in ["en", "fr"] {
        let catalog = Catalog::bundled(tag).expect("a bundled catalog");
        for width in [SETTINGS_MINIMUM_SIZE.width, SETTINGS_SIZE.width, 1300.0, 1900.0] {
            let mut view = view(catalog, width);
            view.activate(Target::Nav(Page::Start), Instant::now());
            view.focus_visible = true;
            for line in 0..view.model.band.len() {
                view.focus = Some(Target::BandRow(line));
                draw(&device, &mut view);
                let tools: Vec<usize> = view
                    .hits
                    .iter()
                    .filter_map(|(_, target)| match target {
                        Target::BandTool(at, _) => Some(*at),
                        _ => None,
                    })
                    .collect();
                assert!(!tools.is_empty() && tools.iter().all(|at| *at == line), "only the focused line's tools");
                assert_eq!(strays(&view), [], "line {line} focused in {tag} at {width}");
            }
        }
    }
}
