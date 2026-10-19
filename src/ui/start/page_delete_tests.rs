//! Deleting a page asks first, and the question counts every tile the page
//! holds, those inside its groups too, shown or not.

// -- Crate Imports --
use super::edit::MenuAction;
use super::start_tests::opened;
use crate::config::{StartItem, StartPage, StartTile, TileAppearance, TileSize};

fn tile(label: &str) -> StartTile {
    StartTile {
        size: TileSize::Medium,
        label: label.to_owned(),
        target: None,
        locked: false,
        record: Some(format!("tile.{label}")),
        label_from_app: false,
        default_name: None,
        target_path: None,
        appearance: TileAppearance::default(),
    }
}

fn question(items: Vec<StartItem>) -> String {
    let mut start = opened(items);
    start.layout.pages[0].record = Some("page.one".to_owned());
    start
        .layout
        .pages
        .push(StartPage::flowing(None, Vec::new(), Some("page.two".to_owned())));
    start
        .more_rows()
        .into_iter()
        .find_map(|row| match row.action {
            Some(MenuAction::ConfirmEdit { question, .. }) if question.contains("page") => Some(question),
            _ => None,
        })
        .expect("the delete row asks first")
}

#[test]
fn the_delete_question_counts_the_tiles_in_the_page_s_groups_too() {
    let group = StartItem::Folder {
        name: "Work".to_owned(),
        size: TileSize::Wide.footprint(),
        tiles: vec![tile("b"), tile("c"), tile("d")],
        hidden: 0,
        record: "folder.work".to_owned(),
    };
    assert_eq!(
        question(vec![StartItem::Tile(tile("a")), group]),
        "Delete this page and its 4 tiles?"
    );
    assert_eq!(question(vec![StartItem::Tile(tile("a"))]), "Delete this page and its tile?");
    let with_hidden = StartItem::Folder {
        name: "Tools".to_owned(),
        size: TileSize::Medium.footprint(),
        tiles: vec![tile("e")],
        hidden: 2,
        record: "folder.tools".to_owned(),
    };
    assert_eq!(question(vec![with_hidden]), "Delete this page and its 3 tiles?", "hidden ones count too");
    assert_eq!(question(Vec::new()), "Delete this page?");
}
