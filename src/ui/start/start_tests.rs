//! Start's keys against the grid's edge: they reach exactly the tiles that are
//! drawn. Also the opened Start the input tests share.

// -- Crate Imports --
use super::tiles::{is_shown, placements};
use super::{
    START_SIZE, Start, StartActionEntry, StartContent, StartKey, StartKeyEvent, StartModifiers,
    StartPlacement, Target,
};
use crate::config::{
    BarStyle, CellPlacement, GRID_ROWS, LayoutNotice, PanelSide, StartItem, StartLayout, StartPage,
    StartTile, TileSize,
};
use crate::ui::widget::QuickAction;

/// Start opened on one page of `items`, with Lock and a Restart that asks
/// first among its actions.
pub(super) fn opened(items: Vec<StartItem>) -> Start {
    let entry = |label: &str, action, confirm: Option<&str>| StartActionEntry {
        label: label.to_owned(),
        action,
        confirm: confirm.map(str::to_owned),
        keywords: String::new(),
        note: None,
    };
    let mut start = Start::new(crate::locale::Catalog::english());
    start.prepare_open(
        StartContent {
            catalog: crate::locale::Catalog::english(),
            layout: StartLayout {
                pages: vec![StartPage::flowing(None, items, None)],
                ..StartLayout::default()
            },
            actions: vec![
                entry("Lock", QuickAction::Lock, None),
                entry("Restart", QuickAction::Restart, Some("Restart?")),
            ],
            style: BarStyle::Premium,
            side: PanelSide::Right,
            lock_layout: false,
            lock_layout_in_config: false,
            commands: Default::default(),
            windows: Vec::new(),
            answer_sources: crate::ui::start::answers::utc_sources(),
            account: Default::default(),
        },
        StartPlacement {
            size: START_SIZE,
            seam: None,
            flush_edge: None,
            account_layout: Default::default(),
            notch_size: Default::default(),
        },
    );
    start
}

/// A key going down.
pub(super) fn press(key: StartKey, repeat: bool) -> StartKeyEvent {
    StartKeyEvent::Pressed {
        key,
        modifiers: StartModifiers::default(),
        repeat,
    }
}

fn small_tiles(count: usize) -> Vec<StartItem> {
    (0..count)
        .map(|index| {
            StartItem::Tile(StartTile {
                size: TileSize::Small,
                label: format!("Tile {index}"),
                target: None,
                locked: false,
                record: None,
                label_from_app: false,
                default_name: None,
                target_path: None,
                appearance: Default::default(),
            })
        })
        .collect()
}

#[test]
fn the_keys_reach_only_the_tiles_the_grid_draws() {
    // Twelve columns by twelve rows of small tiles: 144 drawn, 16 below the
    // grid.
    let mut start = opened(small_tiles(160));
    assert_eq!(start.drawn_tiles().len(), 144);
    start.on_key(press(StartKey::End, false));
    assert_eq!(start.focus, Some(Target::Tile(143)));
    start.on_key(press(StartKey::Down, false));
    assert_eq!(start.focus, Some(Target::Tile(143)));
    start.on_key(press(StartKey::Right, false));
    assert!(matches!(start.focus, Some(Target::Gear | Target::Power)), "Right at the edge crosses to the panel");
    for _ in 0..300 {
        start.on_key(press(StartKey::Tab, false));
        assert!(!matches!(start.focus, Some(Target::Tile(index)) if index >= 144));
    }
}

#[test]
fn the_drawn_tiles_are_always_the_first_ones_of_a_page() {
    let body = super::geometry::StartGeometry::of(START_SIZE, PanelSide::Right).body;
    let sizes = [
        TileSize::Small,
        TileSize::Medium,
        TileSize::Wide,
        TileSize::Large,
    ];
    let mut seed = 0x9E37_79B9_u32;
    for _ in 0..200 {
        let items: Vec<StartItem> = (0..40)
            .map(|index| {
                seed ^= seed << 13;
                seed ^= seed >> 17;
                seed ^= seed << 5;
                StartItem::Tile(StartTile {
                    size: sizes[(seed % 4) as usize],
                    label: format!("Tile {index}"),
                    target: None,
                    locked: false,
                    record: None,
                    label_from_app: false,
                    default_name: None,
                    target_path: None,
                    appearance: Default::default(),
                })
            })
            .collect();
        let page = StartPage::flowing(None, items, None);
        let shown: Vec<bool> = placements(&page)
            .into_iter()
            .map(|placed| is_shown(placed, body))
            .collect();
        let count = shown.iter().take_while(|drawn| **drawn).count();
        assert!(shown[count..].iter().all(|drawn| !drawn), "{shown:?}");
    }
}

#[test]
fn a_change_shown_in_edit_mode_updates_the_side_panel_in_place_and_stays_editing() {
    use super::{CommandContent, Landing, SideSlot, SideTarget};
    use crate::config::TileTarget;
    let mut start = opened(Vec::new());
    start.enter_edit_mode();
    let item = SideSlot::Action(SideTarget::Command(TileTarget::Command("winver".to_owned())));
    let commands = CommandContent {
        side: vec![item.clone()],
        ..CommandContent::default()
    };
    let layout = start.layout.clone();
    start.show_changes(layout, commands, Landing::default(), std::time::Instant::now());
    assert_eq!(start.runs.commands.side, [item], "the added item shows");
    assert!(start.arrange.editing, "edit mode stays");
}

#[test]
fn enter_on_a_conversion_copies_it_with_a_plain_space() {
    let mut start = opened(small_tiles(2));
    for character in "10 km in mi".chars() {
        start.on_key(StartKeyEvent::Character(character));
    }
    let outcome = start.on_key(press(StartKey::Enter, false));
    assert_eq!(
        outcome.action,
        super::StartAction::Run(super::StartRun::Copy("6.21371 mi".to_owned()))
    );
}


#[test]
fn a_tile_not_drawn_ahead_of_the_drawn_ones_is_never_reached_by_the_keys() {
    let tile = |label: &str, size| {
        StartItem::Tile(StartTile {
            size,
            label: label.to_owned(),
            target: None,
            locked: false,
            record: Some(format!("tile.{label}")),
            label_from_app: false,
            default_name: None,
            target_path: None,
            appearance: Default::default(),
        })
    };
    let at = |column, row, side| CellPlacement {
        column,
        row,
        columns: side,
        rows: side,
    };
    let mut items = vec![tile("first", TileSize::Medium)];
    let mut cells = vec![at(0, GRID_ROWS, 2)];
    for index in 0..6u32 {
        items.push(tile(&format!("t{index}"), TileSize::Large));
        cells.push(at((index % 3) * 4, (index / 3) * 4, 4));
    }
    let second = StartPage {
        name: None,
        items: vec![tile("z", TileSize::Medium)],
        record: None,
        cells: vec![at(0, 0, 2)],
    };
    let mut start = opened(Vec::new());
    start.layout = StartLayout {
        pages: vec![StartPage { name: None, items, record: None, cells }, second],
        ..StartLayout::default()
    };
    assert_eq!(start.drawn_tiles(), [1, 2, 3, 4, 5, 6]);
    start.on_key(press(StartKey::Home, false));
    assert_eq!(start.focus, Some(Target::Tile(1)));
    for _ in 0..40 {
        start.on_key(press(StartKey::Tab, false));
        assert_ne!(start.focus, Some(Target::Tile(0)));
    }
    start.on_key(press(StartKey::PageDown, false));
    start.on_key(press(StartKey::PageUp, false));
    assert_ne!(start.focus, Some(Target::Tile(0)), "a page flip lands on a drawn tile");
    start.focus = Some(Target::Tile(0));
    let outcome = start.on_key(press(StartKey::Enter, false));
    assert_eq!(outcome.action, super::StartAction::None, "Enter opens nothing undrawn");
}

#[test]
fn what_reading_the_layout_moved_is_said_once_with_nothing_to_undo() {
    let mut start = opened(small_tiles(2));
    let layout = StartLayout {
        notice: LayoutNotice {
            spilled: 2,
            landed_on: Some(1),
            ..LayoutNotice::default()
        },
        ..start.layout.clone()
    };
    let now = std::time::Instant::now();
    start.take_layout(layout.clone(), now);
    let footer = start.arrange.footer.take().expect("the footer says it");
    assert_eq!(footer.text, "2 tiles had no room on their page; they show on page 2.");
    assert!(!footer.offers_step);
    start.take_layout(layout.clone(), now);
    assert!(start.arrange.footer.is_none(), "said once");
    let out_of_a_tab = StartLayout {
        notice: LayoutNotice {
            evicted: 3,
            ..LayoutNotice::default()
        },
        ..layout
    };
    start.take_layout(out_of_a_tab, now);
    let footer = start.arrange.footer.take().expect("the footer says it");
    assert_eq!(footer.text, "3 items had no room in their tabs; they show on the page.");
}

#[test]
fn tab_walks_the_tiles_in_reading_order_whatever_their_order_in_the_file() {
    let tile = |label: &str| {
        StartItem::Tile(StartTile {
            size: TileSize::Medium,
            label: label.to_owned(),
            target: None,
            locked: false,
            record: Some(format!("tile.{label}")),
            label_from_app: false,
            default_name: None,
            target_path: None,
            appearance: Default::default(),
        })
    };
    let at = |column, row| CellPlacement {
        column,
        row,
        columns: 2,
        rows: 2,
    };
    let mut start = opened(Vec::new());
    start.layout = StartLayout {
        pages: vec![StartPage {
            name: None,
            items: vec![tile("low"), tile("first"), tile("second"), tile("middle")],
            record: None,
            cells: vec![at(6, 4), at(0, 0), at(4, 0), at(2, 2)],
        }],
        ..StartLayout::default()
    };
    let mut reached = Vec::new();
    for _ in 0..20 {
        start.on_key(press(StartKey::Tab, false));
        if let Some(Target::Tile(index)) = start.focus {
            if !reached.contains(&index) {
                reached.push(index);
            }
        }
    }
    assert_eq!(reached, [1, 2, 3, 0]);
}
