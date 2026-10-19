//! Where words begin and end in a field's text, by character. A word is a run
//! of letters and digits (accented ones included), a run of spaces is a gap,
//! and a run of anything else (punctuation, symbols, emoji) is its own stop.
//! A combining mark, a joiner, a variation selector or a skin tone stays with
//! the character before it, so an accent typed as a separate mark and an
//! emoji built of several characters are never split, by a word or by a
//! plain arrow, Backspace or Delete.

/// What kind of run a character belongs to.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Kind {
    Word,
    Space,
    Other,
}

/// Whether `character` only changes the one before it.
fn extends(character: char) -> bool {
    matches!(
        u32::from(character),
        0x0300..=0x036F
            | 0x1AB0..=0x1AFF
            | 0x1DC0..=0x1DFF
            | 0x200D
            | 0x20D0..=0x20FF
            | 0xFE00..=0xFE0F
            | 0xFE20..=0xFE2F
            | 0x1F3FB..=0x1F3FF
            | 0xE0020..=0xE007F
    )
}

fn kind_of(character: char) -> Kind {
    if character.is_whitespace() {
        Kind::Space
    } else if character.is_alphanumeric() || character == '_' {
        Kind::Word
    } else {
        Kind::Other
    }
}

/// Each character's kind, an extending one taking the kind before it, and
/// the one after a joiner too.
fn kinds(characters: &[char]) -> Vec<Kind> {
    let mut kinds: Vec<Kind> = Vec::with_capacity(characters.len());
    for (index, character) in characters.iter().enumerate() {
        let joined = index > 0 && characters[index - 1] == '\u{200D}';
        let kind = match kinds.last() {
            Some(before) if extends(*character) || joined => *before,
            _ => kind_of(*character),
        };
        kinds.push(kind);
    }
    kinds
}

/// Whether a cluster drawn as one begins at `index`: a character that
/// extends the one before it, or follows a joiner, does not begin one.
fn begins_cluster(characters: &[char], index: usize) -> bool {
    index == 0
        || index >= characters.len()
        || !(extends(characters[index]) || characters[index - 1] == '\u{200D}')
}

/// The caret stop after `caret` that a plain arrow or Delete reaches: past
/// the whole cluster, a letter with its marks or an emoji of several
/// characters.
pub(in crate::ui) fn cluster_end(characters: &[char], caret: usize) -> usize {
    let mut at = (caret + 1).min(characters.len());
    while !begins_cluster(characters, at) {
        at += 1;
    }
    at
}

/// The caret stop before `caret` that a plain arrow or Backspace reaches:
/// the start of the cluster before it.
pub(in crate::ui) fn cluster_start(characters: &[char], caret: usize) -> usize {
    let mut at = caret.min(characters.len()).saturating_sub(1);
    while !begins_cluster(characters, at) {
        at -= 1;
    }
    at
}

/// Where Ctrl+Left lands from `caret`: the start of the word (or run) before
/// it, past any spaces.
pub(in crate::ui) fn word_start_before(characters: &[char], caret: usize) -> usize {
    let kinds = kinds(characters);
    let mut at = caret.min(kinds.len());
    while at > 0 && kinds[at - 1] == Kind::Space {
        at -= 1;
    }
    let Some(kind) = at.checked_sub(1).map(|before| kinds[before]) else {
        return 0;
    };
    while at > 0 && kinds[at - 1] == kind {
        at -= 1;
    }
    at
}

/// Where Ctrl+Right lands from `caret`: past the word (or run) it stands in,
/// then past the spaces after it, at the start of the next one.
pub(in crate::ui) fn word_start_after(characters: &[char], caret: usize) -> usize {
    let kinds = kinds(characters);
    let mut at = caret.min(kinds.len());
    if let Some(kind) = kinds.get(at).copied().filter(|kind| *kind != Kind::Space) {
        while at < kinds.len() && kinds[at] == kind {
            at += 1;
        }
    }
    while at < kinds.len() && kinds[at] == Kind::Space {
        at += 1;
    }
    at
}

/// The run a double click on the character at `index` selects: the word,
/// the spaces or the symbols it belongs to; past the end, the last one's.
pub(in crate::ui) fn run_around(characters: &[char], index: usize) -> (usize, usize) {
    let kinds = kinds(characters);
    if kinds.is_empty() {
        return (0, 0);
    }
    let at = index.min(kinds.len() - 1);
    let kind = kinds[at];
    let mut start = at;
    while start > 0 && kinds[start - 1] == kind {
        start -= 1;
    }
    let mut end = at + 1;
    while end < kinds.len() && kinds[end] == kind {
        end += 1;
    }
    (start, end)
}
