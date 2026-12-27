//! What the History panel is handed for each row: the well's content, the
//! thumbnail's state, the two lines of text as the application worded them,
//! the actions a hovered row offers, and the one a click does. A row is a
//! value; the panel never learns what an entry is. `key` is the application's
//! handle for the entry, handed back with an action.

// -- Crate Imports --
use crate::config::{Module, ModuleSet};
use crate::locale::{Catalog, TextKey};
use crate::ui::copy::{
    HISTORY_EDIT, HISTORY_OPEN, HISTORY_PRESS_CHORD, HISTORY_PRESS_KEY, HISTORY_TIP_COPY, HISTORY_TIP_COPY_FILE, HISTORY_TIP_SHOW_FOLDER, HISTORY_TIP_STAR, HISTORY_TIP_STARRED,
};

/// What a row's well shows when it has no picture to show.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Well {
    /// A screenshot.
    Picture,
    /// A recording.
    Video,
    /// Text read from the screen.
    Letters,
    /// A picked colour, as red, green and blue.
    Colour(u8, u8, u8),
    /// A measure.
    Ruler,
}

/// How a row's thumbnail draws.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RowThumb {
    /// The image under this key: loading while the device does not hold it,
    /// the placeholder once it is marked as one that will not come.
    Image(u64),
    /// On its way, or its file is not checked yet: the kind's glyph.
    Loading,
    /// No picture.
    None,
}

/// A small mark ahead of a row's second line.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DetailMark {
    Warning,
    Clipboard,
}

/// The ink of a row's second line and its mark.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DetailInk {
    Secondary,
    Tertiary,
    Critical,
}

/// A row's second line.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RowDetail {
    pub mark: Option<DetailMark>,
    pub ink: DetailInk,
    pub text: String,
}

impl RowDetail {
    /// Plain words in the secondary ink.
    pub fn plain(text: String) -> RowDetail {
        RowDetail { mark: None, ink: DetailInk::Secondary, text }
    }
}

/// What a row can do.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RowAct {
    /// Open a still in the Hexsnap editor, which it leads with.
    Edit,
    Open,
    ShowInFolder,
    /// Copy a colour's code or a measure's text.
    Copy,
    /// Copy a recording's file.
    CopyFile,
    /// Copy a still as an image: it is read first, so the row says how it
    /// went once the application tells.
    CopyImage,
    /// Star the colour, or take its star away: `on` while it is starred.
    Star { on: bool },
}

impl RowAct {
    /// The words of the tip on the icon that does it.
    pub fn tip(self) -> TextKey {
        match self {
            RowAct::Copy | RowAct::CopyImage => HISTORY_TIP_COPY,
            RowAct::CopyFile => HISTORY_TIP_COPY_FILE,
            RowAct::Edit => HISTORY_EDIT,
            RowAct::Open => HISTORY_OPEN,
            RowAct::ShowInFolder => HISTORY_TIP_SHOW_FOLDER,
            RowAct::Star { on: false } => HISTORY_TIP_STAR,
            RowAct::Star { on: true } => HISTORY_TIP_STARRED,
        }
    }

    /// Whether doing it leaves the panel: it opens something else.
    pub(super) fn leaves(self) -> bool {
        matches!(self, RowAct::Edit | RowAct::Open | RowAct::ShowInFolder)
    }

    /// Whether it is a copy, which Ctrl+C does.
    pub(in crate::ui) fn copies(self) -> bool {
        matches!(self, RowAct::Copy | RowAct::CopyFile | RowAct::CopyImage)
    }
}

/// An act and whether the entry can do it now: a file that is gone cannot
/// be opened, shown or copied.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct RowAction {
    pub act: RowAct,
    pub enabled: bool,
}

/// One row of the panel.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct HistoryRow {
    pub key: u64,
    pub well: Well,
    pub thumb: RowThumb,
    /// A recording's length, on its well.
    pub length: Option<String>,
    pub title: String,
    /// The title is quiet: its file is gone.
    pub dimmed: bool,
    pub detail: RowDetail,
    /// The icons a hovered or focused row shows, left to right.
    pub actions: Vec<RowAction>,
    /// What a click or Enter on the row does.
    pub primary: Option<RowAction>,
    /// Open with the program Windows keeps for the file, when the row's
    /// primary act is another one (a still's Edit): the menu offers it.
    pub open: Option<RowAction>,
}

/// What the panel lists, newest first, the capture key the empty panel
/// names, and the modules not added.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct HistoryFeed {
    pub rows: Vec<HistoryRow>,
    pub capture_key: Option<String>,
    pub not_added: ModuleSet,
}

impl HistoryFeed {
    /// How to capture, as the empty panel says it; nothing without Hexsnap,
    /// which has no key to press.
    pub(super) fn hint(&self, catalog: &Catalog) -> Option<String> {
        if self.not_added.has(Module::Hexsnap) {
            return None;
        }
        Some(match &self.capture_key {
            Some(key) => catalog.fill(HISTORY_PRESS_CHORD, [key.as_str()]),
            None => catalog.text(HISTORY_PRESS_KEY).to_owned(),
        })
    }
}

/// `text` cut in the middle, its start and its end kept around an ellipsis,
/// so the longest start and end that fit `room` stay, the end a little
/// shorter: a file name keeps the end of its name.
pub(in crate::ui) fn middle_trimmed(text: &str, room: f32, measure: &dyn Fn(&str) -> f32) -> String {
    if measure(text) <= room {
        return text.to_owned();
    }
    let characters: Vec<char> = text.chars().collect();
    let kept = |keep: usize| {
        let tail = keep * 2 / 5;
        let head = keep - tail;
        let start: String = characters[..head].iter().collect();
        let end: String = characters[characters.len() - tail..].iter().collect();
        format!("{start}\u{2026}{end}")
    };
    let (mut low, mut high) = (0, characters.len().saturating_sub(1));
    while low < high {
        let middle = (low + high).div_ceil(2);
        if measure(&kept(middle)) <= room {
            low = middle;
        } else {
            high = middle - 1;
        }
    }
    kept(low)
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::middle_trimmed;

    /// Ten units a character, so a room of 100 holds ten.
    fn ten(text: &str) -> f32 {
        text.chars().count() as f32 * 10.0
    }

    #[test]
    fn a_name_that_fits_stays_and_a_long_one_is_cut_in_the_middle_keeping_its_end() {
        assert_eq!(middle_trimmed("short.png", 100.0, &ten), "short.png");
        let cut = middle_trimmed("Screenshot 2026-11-09 145204.png", 100.0, &ten);
        assert_eq!(cut.chars().count(), 10, "{cut}");
        assert!(cut.starts_with("Scre") && cut.ends_with("png") && cut.contains('\u{2026}'), "{cut}");
    }

    #[test]
    fn a_room_for_nothing_leaves_the_ellipsis_alone() {
        assert_eq!(middle_trimmed("abcdef", 10.0, &ten), "\u{2026}");
        assert_eq!(middle_trimmed("", 0.0, &ten), "");
    }
}
