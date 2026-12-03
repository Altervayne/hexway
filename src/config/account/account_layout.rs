//! `[account] layout`: how Start's head shows the person, and the one rule
//! that decides what is drawn when the chosen layout does not fit the bar or
//! the screen.

// -- Crate Imports --
use crate::config::docking::DockEdge;
use crate::config::look::parse_token;

/// How the account sits in Start.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum AccountLayout {
    #[default]
    Compact,
    Row,
    Stacked,
    TwoLines,
    /// The avatar overhangs the panel's edge.
    Notch,
    InSearch,
    Footer,
}

impl AccountLayout {
    pub(super) const TOKENS: [(AccountLayout, &'static str); 7] = [
        (AccountLayout::Compact, "compact"),
        (AccountLayout::Row, "row"),
        (AccountLayout::Stacked, "stacked"),
        (AccountLayout::TwoLines, "two_lines"),
        (AccountLayout::Notch, "notch"),
        (AccountLayout::InSearch, "search"),
        (AccountLayout::Footer, "footer"),
    ];

    /// What the key's error names as usable.
    pub(super) const EXPECTED: &'static str = "compact, row, stacked, two_lines, notch, search, or footer";

    /// The token `settings.ini` writes.
    pub fn token(self) -> &'static str {
        Self::TOKENS
            .iter()
            .find(|(layout, _)| *layout == self)
            .map_or("compact", |(_, token)| token)
    }

    /// The layout a token names, ignoring case.
    pub(super) fn parse(raw_value: &str) -> Option<AccountLayout> {
        parse_token(raw_value.trim(), &Self::TOKENS, Self::EXPECTED).ok()
    }
}

/// What Start draws for the `chosen` layout. The notch cannot hang off a top
/// bar's edge, nor take Start below its fewest rows (`room_for_notch` false):
/// both draw Stacked. Every other layout is drawn as chosen.
#[cfg_attr(not(test), expect(dead_code, reason = "Start does not read the layout yet"))]
pub fn drawn_layout(chosen: AccountLayout, edge: Option<DockEdge>, room_for_notch: bool) -> AccountLayout {
    match chosen {
        AccountLayout::Notch if edge == Some(DockEdge::Top) || !room_for_notch => AccountLayout::Stacked,
        other => other,
    }
}
