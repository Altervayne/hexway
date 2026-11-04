//! Start's side panel in the `[start]` keys: `side`, the side of Start it
//! runs down, and `side_items`, what it holds between the account and power.
//! `side_items` is a comma list, or `none`: `divider`, an entry
//! (`builtin:<action>`, `command.<id>`, `routine.<id>`), or `icons:` with
//! entries apart by spaces. Names and
//! icons come from what an entry names, never from the list. An item this
//! build cannot read is kept in its place as written, and written back only
//! while it holds no control character, so one such never blocks a later
//! write. A layer with no `side_items` but the retired `band` reads the
//! band's entries as its first icon row, before the default list less what
//! that row holds.

// -- Crate Imports --
use super::start_keys::BandEntry;

/// The most items an edit makes; the reader keeps however many are written.
pub const SIDE_ITEMS_CAP: usize = 32;
/// The most entries an edit puts in one icon row: a line of the panel.
pub const ICON_ROW_CAP: usize = 5;

/// What the side panel holds when no file sets it: the person's places, a
/// divider, then Windows' tools.
const DEFAULT_SIDE_ITEMS: [&str; 8] = [
    "builtin:user_folder",
    "builtin:downloads",
    "builtin:this_pc",
    "builtin:file_explorer",
    "divider",
    "builtin:control_panel",
    "builtin:run_dialog",
    "builtin:settings",
];

/// One item of the side panel as `side_items` writes it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum SideItem {
    /// An entry shown with its icon and name, the panel's width.
    Action(BandEntry),
    /// Entries shown as icons alone, side by side.
    Icons(Vec<BandEntry>),
    Divider,
    /// An item this build cannot read, as written.
    Unreadable(String),
}

impl SideItem {
    /// How "+ Add" puts `entry` on the panel: a screen tool as an icon on a
    /// row of its own, every other entry with its name. Its menu switches it.
    pub fn offered(entry: BandEntry) -> SideItem {
        match &entry {
            BandEntry::Builtin(token) if token == "measure" || token == "pick_colour" => SideItem::Icons(vec![entry]),
            _ => SideItem::Action(entry),
        }
    }

    /// The side panel Start shows when no file sets one.
    pub fn default_items() -> Vec<SideItem> {
        DEFAULT_SIDE_ITEMS.iter().map(|text| SideItem::parse(text)).collect()
    }

    /// A list as written: its items in order, or none for `none`. Empty
    /// pieces between commas are passed over.
    pub fn parse_list(value: &str) -> Vec<SideItem> {
        if value.trim().eq_ignore_ascii_case("none") {
            return Vec::new();
        }
        value
            .split(',')
            .filter(|text| !text.trim().is_empty())
            .map(SideItem::parse)
            .collect()
    }

    /// One item as written, ignoring ASCII case. `account` and `power` name
    /// Start's own fixed ends and are kept as unreadable.
    fn parse(text: &str) -> SideItem {
        let text = text.trim();
        if text.eq_ignore_ascii_case("divider") {
            return SideItem::Divider;
        }
        let prefix = "icons:";
        let row = text.get(..prefix.len()).filter(|start| start.eq_ignore_ascii_case(prefix));
        if row.is_some() {
            let entries = text[prefix.len()..]
                .split_ascii_whitespace()
                .map(|entry| BandEntry::parse(entry).unwrap_or_else(|| BandEntry::Unreadable(entry.to_owned())))
                .collect();
            return SideItem::Icons(entries);
        }
        match BandEntry::parse(text) {
            Some(entry) => SideItem::Action(entry),
            None => SideItem::Unreadable(text.to_owned()),
        }
    }

    /// The list as written: `none` when empty, items apart by `, `, an icon
    /// row's entries by a space. What holds a control character is left
    /// off, so the value always writes.
    pub fn list_text(items: &[SideItem]) -> String {
        let written: Vec<String> = items.iter().flat_map(SideItem::texts).collect();
        match written.is_empty() {
            true => "none".to_owned(),
            false => written.join(", "),
        }
    }

    /// The item as written, nothing for one holding a control character; an
    /// icon row's entry holding a space follows its row as an item of its
    /// own, so a read never splits it in two.
    fn texts(&self) -> Vec<String> {
        let writable = |text: &String| !text.chars().any(char::is_control);
        match self {
            SideItem::Divider => vec!["divider".to_owned()],
            SideItem::Action(entry) => Some(entry.text()).filter(writable).into_iter().collect(),
            SideItem::Icons(entries) => {
                let (row, apart): (Vec<String>, Vec<String>) = entries
                    .iter()
                    .map(BandEntry::text)
                    .filter(writable)
                    .partition(|text| !text.contains(char::is_whitespace));
                let row = format!("icons: {}", row.join(" ")).trim_end().to_owned();
                std::iter::once(row).chain(apart).collect()
            }
            SideItem::Unreadable(text) => Some(text.clone()).filter(writable).into_iter().collect(),
        }
    }

    /// The panel the retired band's entries make: the band as the first
    /// icon row (an entry holding a space just after it, whole), then the
    /// default list less what the row holds; an empty band, the default
    /// list alone.
    pub fn from_band(band: &[BandEntry]) -> Vec<SideItem> {
        let defaults = SideItem::default_items();
        if band.is_empty() {
            return defaults;
        }
        // An entry holding a space cannot sit in a row: it follows it.
        let (row, apart): (Vec<BandEntry>, Vec<BandEntry>) =
            band.iter().cloned().partition(|entry| !entry.text().contains(char::is_whitespace));
        let mut items = vec![SideItem::Icons(row)];
        items.extend(apart.into_iter().map(|entry| SideItem::Unreadable(entry.text())));
        items.extend(defaults.into_iter().filter(|item| match item {
            SideItem::Action(entry) => !band.contains(entry),
            _ => true,
        }));
        items
    }

    /// The entries the item runs: an action's one, an icon row's.
    pub fn entries(&self) -> &[BandEntry] {
        match self {
            SideItem::Action(entry) => std::slice::from_ref(entry),
            SideItem::Icons(entries) => entries,
            SideItem::Divider | SideItem::Unreadable(_) => &[],
        }
    }
}

/// The side of Start the side panel runs down, the grid column beside it.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum PanelSide {
    Left,
    #[default]
    Right,
}

impl PanelSide {
    /// The value `settings.ini` writes.
    pub fn token(self) -> &'static str {
        match self {
            PanelSide::Left => "left",
            PanelSide::Right => "right",
        }
    }

    pub(in crate::config) fn parse(raw_value: &str) -> Result<PanelSide, &'static str> {
        match raw_value.trim() {
            value if value.eq_ignore_ascii_case("left") => Ok(PanelSide::Left),
            value if value.eq_ignore_ascii_case("right") => Ok(PanelSide::Right),
            _ => Err("left or right"),
        }
    }
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::{PanelSide, SideItem};
    use crate::config::look::BandEntry;

    fn builtin(token: &str) -> BandEntry {
        BandEntry::Builtin(token.to_owned())
    }

    #[test]
    fn the_screen_tools_are_added_as_icons_and_every_other_entry_with_its_name() {
        assert_eq!(SideItem::offered(builtin("measure")), SideItem::Icons(vec![builtin("measure")]));
        assert_eq!(SideItem::offered(builtin("pick_colour")), SideItem::Icons(vec![builtin("pick_colour")]));
        assert_eq!(SideItem::offered(builtin("snip")), SideItem::Action(builtin("snip")));
        assert_eq!(SideItem::offered(BandEntry::Command("c1".to_owned())), SideItem::Action(BandEntry::Command("c1".to_owned())));
        for token in ["measure", "pick_colour"] {
            assert!(!SideItem::default_items().iter().any(|item| item.entries().contains(&builtin(token))), "{token}: not in the default set");
        }
    }

    #[test]
    fn an_unreadable_entry_holding_a_space_round_trips_whole() {
        let band = [builtin("lock"), BandEntry::Unreadable("old chip".to_owned())];
        let items = SideItem::from_band(&band);
        assert_eq!(items[..2], [SideItem::Icons(vec![builtin("lock")]), SideItem::Unreadable("old chip".to_owned())]);
        let written = SideItem::list_text(&items);
        assert_eq!(SideItem::parse_list(&written), items, "{written}");
        let row = [SideItem::Icons(vec![builtin("lock"), BandEntry::Unreadable("a b".to_owned())])];
        let read = SideItem::parse_list(&SideItem::list_text(&row));
        assert_eq!(read, [SideItem::Icons(vec![builtin("lock")]), SideItem::Unreadable("a b".to_owned())]);
    }

    #[test]
    fn each_kind_reads_ignoring_case_and_spacing_and_none_empties_it() {
        let read = SideItem::parse_list(
            " Divider ,builtin:LOCK, ICONS: builtin:snip  command.c3 routine.Work, command.k1,, routine.r2 ",
        );
        assert_eq!(
            read,
            [
                SideItem::Divider,
                SideItem::Action(builtin("lock")),
                SideItem::Icons(vec![
                    builtin("snip"),
                    BandEntry::Command("c3".to_owned()),
                    BandEntry::Routine("work".to_owned())
                ]),
                SideItem::Action(BandEntry::Command("k1".to_owned())),
                SideItem::Action(BandEntry::Routine("r2".to_owned())),
            ]
        );
        assert_eq!(SideItem::parse_list("none"), []);
        assert_eq!(SideItem::parse_list("icons:"), [SideItem::Icons(Vec::new())]);
        assert_eq!(SideItem::parse_list("icons: icons:"), [SideItem::Icons(vec![BandEntry::Unreadable("icons:".to_owned())])]);
    }

    #[test]
    fn the_fixed_ends_and_anything_else_are_kept_in_place_as_written() {
        let read = SideItem::parse_list("account, builtin:lock, power, path:C:\\x, icons: builtin:snip live:clock");
        assert_eq!(read[0], SideItem::Unreadable("account".to_owned()));
        assert_eq!(read[2], SideItem::Unreadable("power".to_owned()));
        assert_eq!(read[3], SideItem::Unreadable("path:C:\\x".to_owned()));
        assert_eq!(read[4], SideItem::Icons(vec![builtin("snip"), BandEntry::Unreadable("live:clock".to_owned())]));
        assert_eq!(
            SideItem::list_text(&read),
            "account, builtin:lock, power, path:C:\\x, icons: builtin:snip live:clock"
        );
    }

    #[test]
    fn writing_then_reading_is_the_identity_and_never_writes_a_control_character() {
        let lists = [
            SideItem::default_items(),
            SideItem::from_band(&[builtin("lock"), builtin("settings")]),
            vec![SideItem::Divider, SideItem::Divider, SideItem::Icons(Vec::new())],
            Vec::new(),
        ];
        for items in lists {
            let text = SideItem::list_text(&items);
            assert!(!text.chars().any(char::is_control), "{text:?}");
            assert_eq!(SideItem::parse_list(&text), items, "{text}");
        }
        let unwritable = [
            SideItem::Unreadable("bad\tentry".to_owned()),
            SideItem::Action(builtin("lock")),
            SideItem::Icons(vec![builtin("snip"), BandEntry::Unreadable("x\u{7}".to_owned())]),
        ];
        assert_eq!(SideItem::list_text(&unwritable), "builtin:lock, icons: builtin:snip");
        assert_eq!(SideItem::list_text(&[SideItem::Unreadable("\u{1}".to_owned())]), "none");
    }

    #[test]
    fn the_band_becomes_the_first_icon_row_and_the_default_skips_what_it_holds() {
        let converted = SideItem::from_band(&[builtin("lock"), builtin("show_desktop"), builtin("snip"), builtin("settings")]);
        assert_eq!(
            converted[0],
            SideItem::Icons(vec![builtin("lock"), builtin("show_desktop"), builtin("snip"), builtin("settings")])
        );
        let settings = converted.iter().filter(|item| item.entries().contains(&builtin("settings"))).count();
        assert_eq!(settings, 1, "Windows Settings shows once");
        assert_eq!(converted.len(), 1 + SideItem::default_items().len() - 1);
        assert_eq!(SideItem::from_band(&[]), SideItem::default_items());
    }

    #[test]
    fn the_default_is_the_fresh_installs_column() {
        assert_eq!(
            SideItem::list_text(&SideItem::default_items()),
            "builtin:user_folder, builtin:downloads, builtin:this_pc, builtin:file_explorer, divider, \
             builtin:control_panel, builtin:run_dialog, builtin:settings"
        );
        assert_eq!(PanelSide::default(), PanelSide::Right);
        assert_eq!(PanelSide::parse(" LEFT "), Ok(PanelSide::Left));
        assert!(PanelSide::parse("middle").is_err());
    }
}
