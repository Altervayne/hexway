//! What an entry of the history window is, for its filters.

/// What an entry is, for the filters.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum HistoryKind {
    Screenshot,
    Recording,
    Text,
    /// A colour picked at a known time.
    Colour,
    /// A colour Hexpick lists with no pick time: in the Colours view, never
    /// on the timeline.
    Untimed,
    /// A colour the person starred, as the Favourites group lists it.
    Favourite,
    Measure,
}

impl HistoryKind {
    /// Whether selecting an entry of this kind opens the detail sheet: a
    /// colour has none, its detail is docked.
    pub fn has_sheet(self) -> bool {
        !self.is_colour()
    }

    /// Whether the entry is a colour of any kind.
    pub fn is_colour(self) -> bool {
        matches!(self, HistoryKind::Colour | HistoryKind::Untimed | HistoryKind::Favourite)
    }

    /// Whether the entry belongs to the colour history rather than to the
    /// favourites.
    pub fn in_colour_history(self) -> bool {
        matches!(self, HistoryKind::Colour | HistoryKind::Untimed)
    }

    /// Whether All lists it: everything with a place in time.
    pub fn on_timeline(self) -> bool {
        !matches!(self, HistoryKind::Untimed | HistoryKind::Favourite)
    }
}
