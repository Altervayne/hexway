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
use crate::ui::settings::layout::{Block, GROUP_HEIGHT};
use crate::ui::settings::model::ClipboardSpace;
use crate::ui::settings::pages::Page;
use crate::ui::settings::rows::RowId;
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
    let ring = crate::config::store_from_text(crate::ui::settings::ring_page::sample_tests::FULL);
    model.ring = crate::ui::settings::ring_page::sample_tests::ring_model(&ring);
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
            | Target::Fold(_)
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
            Block::Modules(part) => Some(part.bounds()),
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
                .filter(|card| card.top <= middle && middle <= card.bottom)
                .rfind(|card| card.left <= part.left || card.left == column.0)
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
fn the_six_surface_families_stay_in_their_card_on_one_line_from_the_default_width_and_light_previews_fit() {
    use crate::render::theme::Ground;
    use crate::ui::settings::colours::Seed;
    let device = RenderDevice::new().expect("a render device");
    for tag in ["en", "fr"] {
        let catalog = Catalog::bundled(tag).expect("a bundled catalog");
        for width in [SETTINGS_MINIMUM_SIZE.width, SETTINGS_SIZE.width, 1900.0] {
            let mut view = view(catalog, width);
            view.activate(Target::Nav(Page::Appearance), Instant::now());
            draw(&device, &mut view);
            assert_eq!(strays(&view), [], "Appearance in {tag} at {width}");
            let tops: Vec<f32> = view
                .hits
                .iter()
                .filter(|(_, target)| matches!(target, Target::Segment(RowId::Surfaces, _)))
                .map(|(part, _)| part.top)
                .collect();
            assert_eq!(tops.len(), 6, "{tag} at {width}");
            if width >= SETTINGS_SIZE.width {
                assert!(tops.iter().all(|top| *top == tops[0]), "one line in {tag} at {width}: {tops:?}");
            }
            view.model.colours.previewing = Some(Ground::Light);
            view.activate(Target::Button(RowId::CustomizeColours), Instant::now());
            draw(&device, &mut view);
            assert_eq!(strays(&view), [], "Colours previewing light in {tag} at {width}");
            let light = view.hits.iter().any(|(_, target)| *target == Target::SeedTrack(Seed::LightSurfaces, 0));
            assert!(light, "the light seeds show in {tag} at {width}");
        }
    }
}

#[test]
fn the_history_group_and_the_bar_page_stay_in_their_cards_in_every_state_of_the_space_used() {
    const MEGABYTE: u64 = 1 << 20;
    let device = RenderDevice::new().expect("a render device");
    let states = [
        None,
        Some(ClipboardSpace { bytes: 0, images: 0 }),
        Some(ClipboardSpace { bytes: 212 * MEGABYTE, images: 38 }),
        Some(ClipboardSpace { bytes: 500 * MEGABYTE, images: 50 }),
    ];
    for tag in ["en", "fr"] {
        let catalog = Catalog::bundled(tag).expect("a bundled catalog");
        for width in [SETTINGS_MINIMUM_SIZE.width, SETTINGS_SIZE.width, 1900.0] {
            for space in states {
                for page in [Page::Bar, Page::Modules, Page::Hexpick, Page::Hexsnap, Page::Hexspan] {
                    let mut view = view(catalog, width);
                    view.model.screen_tools.snap.clipboard_space = space;
                    view.activate(Target::Nav(page), Instant::now());
                    draw(&device, &mut view);
                    assert_eq!(strays(&view), [], "{page:?} with {space:?} in {tag} at {width}");
                    let hit = |target: Target| view.hits.iter().any(|(_, drawn)| *drawn == target);
                    assert_eq!(hit(Target::Toggle(RowId::KeepHistoryText)), page == Page::Hexsnap, "the switch");
                    assert_eq!(hit(Target::Button(RowId::ManageHistory)), page == Page::Modules, "the way to the window");
                }
            }
        }
    }
}

#[test]
fn each_module_s_page_holds_its_own_groups_in_their_cards() {
    let device = RenderDevice::new().expect("a render device");
    let pages: [(Page, &[&str]); 4] = [
        (Page::Modules, &["History"]),
        (Page::Hexpick, &["Hexpick"]),
        (Page::Hexsnap, &["Hexsnap", "Recording", "History"]),
        (Page::Hexspan, &["Hexspan"]),
    ];
    for tag in ["en", "fr"] {
        let catalog = Catalog::bundled(tag).expect("a bundled catalog");
        for width in [SETTINGS_MINIMUM_SIZE.width, SETTINGS_SIZE.width, 1900.0] {
            for (page, groups) in pages {
                let mut view = view(catalog, width);
                view.activate(Target::Nav(page), Instant::now());
                draw(&device, &mut view);
                let heads = view.layout.blocks.iter().filter_map(|block| match block {
                    Block::Group { bounds, title, .. } => Some((title.clone(), bounds.height())),
                    _ => None,
                });
                let heads: Vec<_> = heads.collect();
                assert_eq!(heads.len(), groups.len(), "{page:?} in {tag} at {width}");
                assert!(heads.iter().all(|(_, height)| *height == GROUP_HEIGHT), "the head keeps its height");
                if tag == "en" {
                    assert_eq!(heads.iter().map(|(title, _)| title.as_str()).collect::<Vec<_>>(), groups);
                }
                assert_eq!(strays(&view), [], "the head's info button and the rows stay in their cards");
            }
        }
    }
}

#[test]
fn the_way_to_the_history_window_is_not_drawn_where_a_program_has_none() {
    let device = RenderDevice::new().expect("a render device");
    let catalog = Catalog::bundled("en").expect("a bundled catalog");
    let mut view = view(catalog, SETTINGS_SIZE.width);
    view.model.screen_tools.snap.history_link_hidden = true;
    view.activate(Target::Nav(Page::Modules), Instant::now());
    draw(&device, &mut view);
    assert!(view.hits.iter().all(|(_, target)| *target != Target::Button(RowId::ManageHistory)));
    view.activate(Target::Nav(Page::Hexsnap), Instant::now());
    draw(&device, &mut view);
    assert!(view.hits.iter().any(|(_, target)| *target == Target::Toggle(RowId::KeepHistoryText)), "the switch is drawn");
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
