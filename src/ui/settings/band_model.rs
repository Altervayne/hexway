//! The side panel as the app hands it to Settings > Start: its items as
//! lines, top to bottom as the panel runs, each entry with its name and what
//! it runs, and the entries "+ Add" offers in each of its cascades.

// -- Crate Imports --
use crate::config::{BandEntry, SideItem};
use crate::locale::TextKey;
use crate::ui::copy::Phrase;
use crate::ui::start::SideTarget;

/// An entry on the panel, or one it could take.
#[derive(Clone, Debug, PartialEq)]
pub struct BandChoice {
    pub entry: BandEntry,
    pub label: String,
    /// A built-in entry's label as a catalog key, so a step that names it
    /// follows the language and not the words of the moment.
    pub copy_label: Option<TextKey>,
    /// What it runs, for its glyph; `None` for an entry this build cannot
    /// read.
    pub item: Option<SideTarget>,
}

impl BandChoice {
    /// `phrase` with `{chip}` naming this entry: its copy, or its own name.
    pub(in crate::ui) fn named_in(&self, phrase: Phrase) -> Phrase {
        match self.copy_label {
            Some(copy) => phrase.with_copy("chip", copy),
            None => phrase.with("chip", self.label.clone()),
        }
    }
}

/// One line of the list. `index` names the item among those an edit names:
/// every item but one this build cannot read.
#[derive(Clone, Debug, PartialEq)]
pub enum BandLine {
    /// An action shown with its name.
    Action { index: usize, choice: BandChoice },
    /// An icon row's head, over its icons.
    IconRow { index: usize, empty: bool },
    /// The `entry`-th icon of the row `index`.
    Icon { index: usize, entry: usize, choice: BandChoice },
    Divider { index: usize },
    /// An item this build cannot read, as written: it keeps its place and
    /// nothing here edits it.
    Unreadable(String),
}

impl BandLine {
    /// The item the line belongs to, and its icon in a row.
    pub(in crate::ui) fn place(&self) -> Option<(usize, Option<usize>)> {
        match self {
            BandLine::Action { index, .. } | BandLine::IconRow { index, .. } | BandLine::Divider { index } => {
                Some((*index, None))
            }
            BandLine::Icon { index, entry, .. } => Some((*index, Some(*entry))),
            BandLine::Unreadable(_) => None,
        }
    }

    /// The entry an action or an icon shows.
    pub(in crate::ui) fn choice(&self) -> Option<&BandChoice> {
        match self {
            BandLine::Action { choice, .. } | BandLine::Icon { choice, .. } => Some(choice),
            _ => None,
        }
    }
}

/// The lines the side panel `items` make, each entry as `chip` makes it.
pub fn band_lines(items: &[SideItem], chip: &dyn Fn(&BandEntry) -> BandChoice) -> Vec<BandLine> {
    let mut lines = Vec::new();
    let mut index = 0;
    for item in items {
        match item {
            SideItem::Action(entry) => lines.push(BandLine::Action { index, choice: chip(entry) }),
            SideItem::Icons(entries) => {
                lines.push(BandLine::IconRow { index, empty: entries.is_empty() });
                let icons = entries.iter().enumerate();
                lines.extend(icons.map(|(entry, held)| BandLine::Icon { index, entry, choice: chip(held) }));
            }
            SideItem::Divider => lines.push(BandLine::Divider { index }),
            SideItem::Unreadable(text) => {
                lines.push(BandLine::Unreadable(text.clone()));
                continue;
            }
        }
        index += 1;
    }
    lines
}

/// The cascades of the list's "+ Add" menu that offer entries.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BandCascade {
    Places,
    Tools,
    QuickCommands,
    Routines,
}

/// An entry the panel could take, in the cascade that offers it.
#[derive(Clone, Debug, PartialEq)]
pub struct BandOffer {
    pub cascade: BandCascade,
    pub choice: BandChoice,
}
