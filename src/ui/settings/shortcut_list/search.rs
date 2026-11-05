//! Narrowing the list: by the three filters, by words typed (a shortcut's
//! label, help, group and key names in English, French and the language
//! shown, accents and case folded), and by a chord, typed or pressed. A
//! query that names a chord with a modifier, or several words that read as
//! one, finds the shortcuts on those keys only; other words find by text,
//! and by keys too when they happen to name one.

// -- Crate Imports --
use super::entry::Entry;
use super::keys::{Chord, parse_chord};
use super::state::{Filter, Find, ListState};
use crate::locale::{Catalog, folded_text};

/// The entries `state` leaves, in their order.
pub(super) fn visible<'entries>(
    entries: &'entries [Entry],
    state: &ListState,
    catalog: &Catalog,
) -> Vec<&'entries Entry> {
    let query = Query::of(state, catalog);
    entries
        .iter()
        .filter(|entry| match state.filter {
            Filter::All => true,
            Filter::CanChange => entry.changeable,
            Filter::NeedsAttention => entry.attention,
        })
        .filter(|entry| query.finds(entry))
        .collect()
}

/// What the typed or pressed words ask for.
enum Query {
    Nothing,
    /// The keys of a chord only.
    Keys(Chord),
    /// Words, and the keys they name if they name some.
    Words { words: Vec<String>, keys: Option<Chord> },
}

impl Query {
    fn of(state: &ListState, catalog: &Catalog) -> Query {
        if let Find::Pressed(chord) = state.find {
            return Query::Keys(chord);
        }
        let folded = folded_text(&state.query);
        let words: Vec<String> = folded.split_whitespace().map(str::to_owned).collect();
        if words.is_empty() {
            return Query::Nothing;
        }
        let typed = parse_chord(&state.query, catalog);
        let several = words.len() > 1 || state.query.contains('+');
        match typed {
            Some(chord) if (chord.key.is_some() && has_modifier(&chord)) || several => Query::Keys(chord),
            keys => Query::Words { words, keys },
        }
    }

    fn finds(&self, entry: &Entry) -> bool {
        match self {
            Query::Nothing => true,
            Query::Keys(chord) => entry.chords.iter().any(|own| own.answers(chord)),
            Query::Words { words, keys } => {
                words.iter().all(|word| entry.words.contains(word.as_str()))
                    || keys.is_some_and(|chord| entry.chords.iter().any(|own| own.answers(&chord)))
            }
        }
    }
}

fn has_modifier(chord: &Chord) -> bool {
    chord.control || chord.alt || chord.shift || chord.windows
}
