//! An invented history for the panel's tests: one item of each kind, the
//! newest first, on the clock `CLOCK` shows.

// -- Std Imports --
use std::sync::Arc;

// -- Crate Imports --
use super::{BoardClock, BoardFile, BoardPanel, BoardPhase, BoardPreview, WinVOffer};
use crate::config::{BarStyle, PanelFilter};
use crate::hexboard::{Item, Kind, Listed};
use crate::locale::Catalog;

pub(in crate::ui) const SIGNATURE: u64 = 1;
pub(in crate::ui) const TEXT: u64 = 2;
pub(in crate::ui) const LINK: u64 = 3;
pub(in crate::ui) const COLOUR: u64 = 4;
pub(in crate::ui) const IMAGE: u64 = 5;
pub(in crate::ui) const FILE: u64 = 6;
pub(in crate::ui) const FILES: u64 = 7;
pub(in crate::ui) const RICH: u64 = 8;
pub(in crate::ui) const MISSING: u64 = 9;

/// Tuesday 22 December 2026, 14:30 UTC, shown an hour later.
pub(in crate::ui) const CLOCK: BoardClock = BoardClock { now: 1_797_949_800_000, offset: 3600 };
const MINUTE: u64 = 60_000;

/// An item copied `minutes` before the clock.
pub(in crate::ui) fn item(id: u64, minutes: u64, kind: Kind, head: &str, source: &str) -> Item {
    let at = CLOCK.now - minutes * MINUTE;
    Item {
        id,
        kind,
        key: [id as u8; 32],
        copied: at,
        used: at,
        copies: 1,
        source: Some(source.to_owned()),
        pinned: false,
        bytes: 40,
        head: head.to_owned(),
        names: Vec::new(),
        dimensions: None,
    }
}

pub(in crate::ui) fn sample_items() -> Vec<Item> {
    let files = |id, minutes, names: &[&str]| Item {
        names: names.iter().map(|name| (*name).to_owned()).collect(),
        ..item(id, minutes, Kind::Files, "", "explorer.exe")
    };
    vec![
        Item { pinned: true, ..item(SIGNATURE, 1600, Kind::Text, "Kind regards, R. from the workshop", "mail.exe") },
        item(TEXT, 2, Kind::Text, "Meeting moved to 15:30, room Cedar", "chat.exe"),
        item(LINK, 6, Kind::Link, "https://fieldnotes.example/winter-routes", "browser.exe"),
        item(COLOUR, 11, Kind::Colour, "#2F7F6B", "Paintworks.exe"),
        Item { bytes: 1_468_006, dimensions: Some((1920, 1080)), ..item(IMAGE, 18, Kind::Image, "", "Paintworks.exe") },
        files(FILE, 65, &["budget-draft.xlsx"]),
        files(FILES, 125, &["ridge-01.jpg", "ridge-02.jpg", "ridge-03.jpg", "contact-sheet.pdf"]),
        item(RICH, 190, Kind::Rich, "Item Qty Price Trays 40 62.00 Compost 2 18.50", "sheets.exe"),
        files(MISSING, 1700, &["old-floorplan.pdf"]),
    ]
}

pub(in crate::ui) fn sample_list() -> Listed {
    Listed::following(&Listed::default(), sample_items())
}

/// The welcome over it, its button past its wait.
pub(in crate::ui) fn sample_welcome(style: BarStyle, catalog: &'static Catalog) -> BoardPanel {
    let mut panel = sample_panel(style, catalog);
    panel.show_welcome();
    panel.acts.welcome = None;
    panel.offer_win_v(Some(WinVOffer::default()));
    panel
}

/// A panel over the sample history, with the content of what is chosen.
pub(in crate::ui) fn sample_panel(style: BarStyle, catalog: &'static Catalog) -> BoardPanel {
    let mut panel = BoardPanel::new(BoardPhase::Waiting, PanelFilter::All, CLOCK, catalog, style);
    panel.set_listed(Arc::new(sample_list()));
    panel.set_preview(MISSING, BoardPreview::Files { files: vec![BoardFile { name: "old-floorplan.pdf".to_owned(), gone: true }], count: 1 });
    panel
}
