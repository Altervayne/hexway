//! The starred colours in the history window's Colours view. A starred colour
//! is listed as an item of its own, whether or not the pick history still
//! holds it, so the stars outlive the history's size and a Clear; its key is
//! made of its value alone, apart from the key of any pick of the same colour.
//! Copy and Star on it reach the application by that key, which is looked up
//! among Hexpick's favourites.

// -- Crate Imports --
use super::super::AppState;
use super::panel_rows::{RowFacts, history_row};
use crate::app::module_history::{FeedItem, UNTIMED};
use crate::config::HexColour;
use crate::ui::{HistoryKind, RowThumb, WindowItem};

/// The key of the starred colour `colour`.
pub(super) fn favourite_key(colour: HexColour) -> u64 {
    let identity = format!("favourite {}", colour.canonical_text());
    identity.bytes().fold(0xcbf2_9ce4_8422_2325, |hash, byte| (hash ^ u64::from(byte)).wrapping_mul(0x0000_0100_0000_01b3))
}

/// The window's item for the starred colour `colour`.
pub(super) fn favourite_item(colour: HexColour, facts: &RowFacts<'_>) -> WindowItem {
    let mut row = history_row(&FeedItem::Colour { colour, picked: UNTIMED }, None, RowThumb::None, facts);
    row.key = favourite_key(colour);
    WindowItem {
        name: row.title.clone(),
        search: vec![colour.canonical_text(), row.title.clone()],
        row,
        kind: HistoryKind::Favourite,
        favourite: true,
        day: None,
        bytes: None,
        strip: None,
        at: None,
        facts: Vec::new(),
        missing: false,
        deletable: false,
        kept_image: false,
    }
}

impl super::ModuleHistoryApp {
    /// `colour` was picked here at `at` (seconds since 1970 UTC) with the
    /// history kept to `size`: the views list it first at once, before the
    /// file holds it. With a size of zero nothing is kept, so nothing is listed.
    pub(in crate::app::state) fn note_colour_pick(&mut self, colour: HexColour, at: i64, size: u32) {
        if size > 0 {
            self.known.note_pick(colour, at);
        }
    }

    /// The writer will not save the picks made here: they leave the views.
    pub(in crate::app::state) fn forget_colour_picks(&mut self) {
        self.known.forget_picks();
    }
}

impl AppState {
    /// The favourite whose row has `key`, when it is still starred.
    pub(super) fn favourite_of_key(&self, key: u64) -> Option<HexColour> {
        self.settings_app.hexpick.favourites().into_iter().find(|colour| favourite_key(*colour) == key)
    }
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::{favourite_item, favourite_key};
    use crate::app::module_history::{FeedItem, ReadAnswer, UNTIMED, WriterHands};
    use crate::app::state::module_history::ModuleHistoryApp;
    use crate::app::state::module_history::panel_rows::{RowFacts, row_key};
    use std::sync::Arc;
    use crate::calendar::WallTime;
    use crate::config::{CopyFormat, HexColour};
    use crate::locale::Catalog;
    use crate::ui::{HistoryKind, RowAct};

    fn colour(text: &str) -> HexColour {
        HexColour::parse(text).expect("a fixture colour")
    }

    fn listed(history: &ModuleHistoryApp) -> Vec<String> {
        let feed = history.known.feed().map(|feed| feed.to_vec()).unwrap_or_default();
        feed.iter()
            .filter_map(|item| match item {
                FeedItem::Colour { colour, .. } => Some(colour.canonical_text()),
                FeedItem::Entry(_) => None,
            })
            .collect()
    }

    #[test]
    fn a_pick_is_listed_only_while_the_history_keeps_picks_and_a_refused_save_takes_it_back() {
        let mut history = ModuleHistoryApp::new(None, WriterHands::SYSTEM);
        let answer = ReadAnswer { feed: Some(Arc::from(Vec::<FeedItem>::new())), states: Vec::new(), fixed: Vec::new(), payload_bytes: 0, moved: Vec::new() };
        history.known.take(answer);
        history.note_colour_pick(colour("#111111"), 1_794_560_400, 0);
        assert!(listed(&history).is_empty(), "a size of zero keeps nothing, so nothing is listed");
        history.note_colour_pick(colour("#222222"), 1_794_560_401, 50);
        assert_eq!(listed(&history), ["#222222"]);
        history.forget_colour_picks();
        assert!(listed(&history).is_empty(), "the writer refused the save: the pick is not listed");
    }

    #[test]
    fn a_star_outlives_the_history_size_and_a_list_that_lacks_its_colour() {
        let catalog = Catalog::bundled("en").expect("bundled");
        let outside = colour("#AA00FF");
        let wall = |instant: i64| WallTime::from_wall_seconds(instant);
        let facts = RowFacts { catalog, format: CopyFormat::Hex, favourites: &[outside], wall: &wall };
        let mut history = ModuleHistoryApp::new(None, WriterHands::SYSTEM);
        let kept = FeedItem::Colour { colour: colour("#111111"), picked: 1_794_560_400 };
        let answer = |feed: Vec<FeedItem>| ReadAnswer { feed: Some(Arc::from(feed)), states: Vec::new(), fixed: Vec::new(), payload_bytes: 0, moved: Vec::new() };
        history.known.take(answer(vec![kept]));
        assert!(!listed(&history).contains(&"#AA00FF".to_owned()), "the history size let it go");
        let item = favourite_item(outside, &facts);
        assert_eq!((item.kind, item.row.title.as_str()), (HistoryKind::Favourite, "#AA00FF"), "it is listed all the same");
        history.known.take(answer(Vec::new()));
        assert!(listed(&history).is_empty());
        assert_eq!(favourite_item(outside, &facts).row.key, item.row.key, "a Clear of the history leaves it, its key unchanged");
    }

    #[test]
    fn a_star_is_an_item_of_its_own_keyed_by_its_value_apart_from_any_pick_of_it() {
        let catalog = Catalog::bundled("en").expect("bundled");
        let orange = colour("#F28C28");
        let wall = |instant: i64| WallTime::from_wall_seconds(instant);
        let facts = RowFacts { catalog, format: CopyFormat::Rgb, favourites: &[orange], wall: &wall };
        let item = favourite_item(orange, &facts);
        assert_eq!((item.kind, item.favourite, item.row.key), (HistoryKind::Favourite, true, favourite_key(orange)));
        assert_eq!(item.row.title, "rgb(242, 140, 40)", "in the copy format");
        assert_ne!(item.row.key, row_key(&FeedItem::Colour { colour: orange, picked: 1_794_560_400 }), "not the key of its pick");
        assert_ne!(item.row.key, row_key(&FeedItem::Colour { colour: orange, picked: UNTIMED }));
        assert_ne!(favourite_key(orange), favourite_key(colour("#3CC4D8")));
        let acts: Vec<RowAct> = item.row.actions.iter().map(|action| action.act).collect();
        assert_eq!(acts, [RowAct::Copy, RowAct::Star { on: true }], "it copies and un-stars; it is no entry to remove");
        assert_eq!(item.search, ["#F28C28", "rgb(242, 140, 40)"]);
    }
}
