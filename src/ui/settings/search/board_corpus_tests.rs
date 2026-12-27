//! The words that find Hexboard's rows, beside the rest of the corpus.

// -- Crate Imports --
use crate::ui::settings::module_rows::BoardRow;
use crate::ui::settings::rows::RowId;

/// A query, the catalog it is typed in, and the row it must find.
pub(super) const BOARD_CORPUS: &[(&str, &str, RowId)] = &[
    ("clipboard", "en", RowId::Board(BoardRow::Keep)),
    ("pictures", "en", RowId::Board(BoardRow::Images)),
    ("expire", "en", RowId::Board(BoardRow::Age)),
    ("incognito", "en", RowId::Board(BoardRow::Pause)),
    ("password manager", "en", RowId::Board(BoardRow::Apps)),
    ("sync", "en", RowId::Board(BoardRow::WindowsOn)),
    ("erase", "en", RowId::Board(BoardRow::Clear)),
    ("win+v", "en", RowId::Board(BoardRow::WinV)),
    ("win+v", "fr", RowId::Board(BoardRow::WinV)),
    ("presse-papiers", "fr", RowId::Board(BoardRow::Keep)),
    ("captures", "fr", RowId::Board(BoardRow::Images)),
    ("expirer", "fr", RowId::Board(BoardRow::Age)),
    ("reprendre", "fr", RowId::Board(BoardRow::Pause)),
    ("mots de passe", "fr", RowId::Board(BoardRow::Apps)),
    ("synchroniser", "fr", RowId::Board(BoardRow::WindowsOn)),
    ("effacer", "fr", RowId::Board(BoardRow::Clear)),
];
