//! What the Keyboard page's list holds besides the lines: the words typed to
//! narrow it, which of the three filters is chosen, and whether a chord is
//! being waited for or was pressed. The model carries it, as the editors'
//! model carries theirs, so a fresh model keeps it.

// -- Crate Imports --
use super::keys::Chord;
use super::line::ShortcutLine;

/// Which shortcuts the list shows.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(in crate::ui) enum Filter {
    #[default]
    All,
    /// The ones whose keys a person can change.
    CanChange,
    /// Clashes, refusals, shadowed keys and a Start that has no shortcut.
    NeedsAttention,
}

impl Filter {
    pub(in crate::ui) const ALL: [Filter; 3] = [Filter::All, Filter::CanChange, Filter::NeedsAttention];
}

/// "Find by keys": waiting for a chord, or the chord that was pressed.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(in crate::ui) enum Find {
    #[default]
    Idle,
    Listening,
    Pressed(Chord),
}

/// What narrows the list now.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ListState {
    pub(in crate::ui) query: String,
    pub(in crate::ui) filter: Filter,
    pub(in crate::ui) find: Find,
    /// A key Find by keys cannot read was pressed while it listened.
    pub(in crate::ui) unread: bool,
}

/// Every shortcut the application lists, and how the page narrows them.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct ShortcutsModel {
    pub lines: Vec<ShortcutLine>,
    pub(in crate::ui) view: ListState,
}

impl ShortcutsModel {
    /// The lines, with nothing narrowing them.
    pub fn new(lines: Vec<ShortcutLine>) -> ShortcutsModel {
        ShortcutsModel { lines, view: ListState::default() }
    }

    /// The model a fresh one replaces keeps its view.
    pub(in crate::ui) fn keep_view(&mut self, view: ListState) {
        self.view = view;
    }
}
