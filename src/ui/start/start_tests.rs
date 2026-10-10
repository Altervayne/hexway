//! Start's keys against the grid's edge: they reach exactly the tiles that are
//! drawn. Also the opened Start the input tests share.

// -- Crate Imports --
use super::tiles::{is_shown, placements};
use super::{
    START_SIZE, Start, StartActionEntry, StartContent, StartKey, StartKeyEvent, StartModifiers,
    StartPlacement, Target,
};
use crate::config::{BarStyle, StartItem, StartLayout, StartPage, StartTile, TileSize};
use crate::ui::widget::QuickAction;

/// Start opened on one page of `items`, with Lock and a Restart that asks
/// first among its actions.
pub(super) fn opened(items: Vec<StartItem>) -> Start {
    let entry = |label: &str, action, confirm: Option<&str>| StartActionEntry {
        label: label.to_owned(),
        action,
        confirm: confirm.map(str::to_owned),
    };
    let mut start = Start::new("person".to_owned(), crate::locale::Catalog::english());
    start.prepare_open(
        StartContent {
            catalog: crate::locale::Catalog::english(),
            layout: StartLayout {
                pages: vec![StartPage {
                    name: None,
                    items,
                    record: None,
                }],
            },
            actions: vec![
                entry("Lock", QuickAction::Lock, None),
                entry("Restart", QuickAction::Restart, Some("Restart?")),
            ],
            style: BarStyle::Premium,
            lock_layout: false,
            lock_layout_in_config: false,
            commands: Default::default(),
            windows: Vec::new(),
        },
        StartPlacement {
            size: START_SIZE,
            seam: None,
            flush_edge: None,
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
    // Twelve columns by eight rows of small tiles: 96 drawn, 24 below the grid.
    let mut start = opened(small_tiles(120));
    assert_eq!(start.shown_tiles(), 96);
    start.on_key(press(StartKey::End, false));
    assert_eq!(start.focus, Some(Target::Tile(95)));
    start.on_key(press(StartKey::Down, false));
    assert_eq!(start.focus, Some(Target::Tile(95)));
    start.on_key(press(StartKey::Right, false));
    assert_eq!(start.focus, Some(Target::Tile(95)));
    for _ in 0..200 {
        start.on_key(press(StartKey::Tab, false));
        assert!(!matches!(start.focus, Some(Target::Tile(index)) if index >= 96));
    }
}

#[test]
fn the_drawn_tiles_are_always_the_first_ones_of_a_page() {
    let body = super::geometry::StartGeometry::of(START_SIZE).body;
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
        let page = StartPage {
            name: None,
            items,
            record: None,
        };
        let shown: Vec<bool> = placements(&page)
            .into_iter()
            .map(|placed| is_shown(placed, body))
            .collect();
        let count = shown.iter().take_while(|drawn| **drawn).count();
        assert!(shown[count..].iter().all(|drawn| !drawn), "{shown:?}");
    }
}

#[test]
fn a_change_shown_in_edit_mode_updates_the_quickbar_in_place_and_stays_editing() {
    use super::{BandItem, BandSlot, CommandContent, Landing};
    use crate::config::TileTarget;
    let mut start = opened(Vec::new());
    start.enter_edit_mode();
    let chip = BandSlot {
        entry: 0,
        item: BandItem::Command(TileTarget::Command("winver".to_owned())),
    };
    let commands = CommandContent {
        band: vec![chip.clone()],
        ..CommandContent::default()
    };
    let layout = start.layout.clone();
    start.show_changes(layout, commands, Landing::default(), std::time::Instant::now());
    assert_eq!(start.runs.commands.band, [chip], "the added chip shows");
    assert!(start.arrange.editing, "edit mode stays");
}
