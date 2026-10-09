//! One INI line, classified by its ASCII structure alone: blank, a whole-line
//! `#`/`;` comment, a `[section]` header, or a `key = value` entry split on the
//! first `=`. Pure and stateless, so a line whose bytes failed to decode still
//! classifies, and the reader that assembles sections can change without
//! touching what a line is.

// ##################
// # Classification #
// ##################

/// What one line is. A header carries its trimmed name, an entry its trimmed key
/// and value.
#[derive(Debug, PartialEq, Eq)]
pub(crate) enum LineKind<'a> {
    Blank,
    Comment,
    Header(Result<&'a str, HeaderFault>),
    Entry(Result<(&'a str, &'a str), EntryFault>),
}

/// Why a `[` line is not a usable header.
#[derive(Debug, PartialEq, Eq)]
pub(crate) enum HeaderFault {
    Unterminated,
    TextAfter,
    EmptyName,
}

/// Why an entry line is not a usable `key = value`.
#[derive(Debug, PartialEq, Eq)]
pub(crate) enum EntryFault {
    MissingAssignment,
    MissingKey,
}

/// Classify one line. Only a leading `#`/`;` opens a comment: a value may hold
/// those characters (a path, a label), so an inline one is part of the value.
/// A header's closing `]` is the first one followed by nothing but an optional
/// comment, so a name may itself hold `]` (`[launcher.Tools [x86]]`) while
/// `[bar] ; see [x]` is still `bar` and a comment.
pub(crate) fn classify_line(line: &str) -> LineKind<'_> {
    let trimmed = line.trim();
    if trimmed.is_empty() {
        return LineKind::Blank;
    }
    if is_comment(trimmed) {
        return LineKind::Comment;
    }
    if let Some(after_open_bracket) = trimmed.strip_prefix('[') {
        return LineKind::Header(classify_header(after_open_bracket));
    }
    let Some((key, value)) = trimmed.split_once('=') else {
        return LineKind::Entry(Err(EntryFault::MissingAssignment));
    };
    let key = key.trim();
    if key.is_empty() {
        return LineKind::Entry(Err(EntryFault::MissingKey));
    }
    LineKind::Entry(Ok((key, value.trim())))
}

/// Find a header's name in the text after its `[`.
fn classify_header(after_open_bracket: &str) -> Result<&str, HeaderFault> {
    let mut has_close_bracket = false;
    for (close_bracket_index, _) in after_open_bracket.match_indices(']') {
        has_close_bracket = true;
        let after_close_bracket = after_open_bracket[close_bracket_index + 1..].trim();
        if after_close_bracket.is_empty() || is_comment(after_close_bracket) {
            let name = after_open_bracket[..close_bracket_index].trim();
            return if name.is_empty() {
                Err(HeaderFault::EmptyName)
            } else {
                Ok(name)
            };
        }
    }
    Err(if has_close_bracket {
        HeaderFault::TextAfter
    } else {
        HeaderFault::Unterminated
    })
}

/// Whether trimmed text starts a comment.
fn is_comment(trimmed: &str) -> bool {
    trimmed.starts_with('#') || trimmed.starts_with(';')
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::{EntryFault, HeaderFault, LineKind, classify_line};

    #[test]
    fn lines_classify_by_their_structure() {
        let cases = [
            ("", LineKind::Blank),
            ("   ", LineKind::Blank),
            ("# note", LineKind::Comment),
            ("  ; note", LineKind::Comment),
            ("[bar]", LineKind::Header(Ok("bar"))),
            ("[ bar ]", LineKind::Header(Ok("bar"))),
            ("[bar];", LineKind::Header(Ok("bar"))),
            ("[bar] ; see [x]", LineKind::Header(Ok("bar"))),
            ("[bar] # note ]", LineKind::Header(Ok("bar"))),
            (
                "[launcher.Tools [x86]]",
                LineKind::Header(Ok("launcher.Tools [x86]")),
            ),
            ("[launcher.T]x]", LineKind::Header(Ok("launcher.T]x"))),
            ("[a]b]", LineKind::Header(Ok("a]b"))),
            ("[bar] main", LineKind::Header(Err(HeaderFault::TextAfter))),
            ("[x] ] y", LineKind::Header(Err(HeaderFault::TextAfter))),
            ("[bar", LineKind::Header(Err(HeaderFault::Unterminated))),
            ("[ ]", LineKind::Header(Err(HeaderFault::EmptyName))),
            ("[] ; note", LineKind::Header(Err(HeaderFault::EmptyName))),
            ("]", LineKind::Entry(Err(EntryFault::MissingAssignment))),
            ("= x", LineKind::Entry(Err(EntryFault::MissingKey))),
            ("a =", LineKind::Entry(Ok(("a", "")))),
            (" a = b = c ", LineKind::Entry(Ok(("a", "b = c")))),
        ];
        for (line, expected) in cases {
            assert_eq!(classify_line(line), expected, "{line:?}");
        }
    }
}
