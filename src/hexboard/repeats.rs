//! Whether a capture only says again what the one before it said. A copy
//! already read can be captured again when it is pasted, or as its program
//! closes: the same formats, byte for byte. Only a digest of the last capture
//! is held.

// -- Crate Imports --
use crate::sha256::sha256;

/// The last capture seen.
#[derive(Default)]
pub struct Repeats {
    last: Option<[u8; 32]>,
}

impl Repeats {
    /// Whether `formats`, each a tag naming its format and its bytes, are
    /// those of the capture before. They become the capture before. A capture
    /// with no format has nothing to compare and never repeats.
    pub fn repeats<'a>(&mut self, formats: impl IntoIterator<Item = (u8, &'a [u8])>) -> bool {
        let mut digests = Vec::new();
        for (tag, bytes) in formats {
            digests.push(tag);
            digests.extend(sha256(bytes));
        }
        if digests.is_empty() {
            self.last = None;
            return false;
        }
        let digest = sha256(&digests);
        self.last.replace(digest) == Some(digest)
    }

    /// Forget the capture before, so the same copy made again counts: after
    /// the watch stopped, or its item was removed.
    pub fn forget(&mut self) {
        self.last = None;
    }
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::Repeats;

    #[test]
    fn only_the_same_formats_and_bytes_as_the_capture_before_repeat_it() {
        let mut repeats = Repeats::default();
        let mut see = |formats: &[(u8, &str)]| repeats.repeats(formats.iter().map(|(tag, bytes)| (*tag, bytes.as_bytes())));
        assert!(!see(&[(1, "x"), (2, "<b>x</b>")]), "the first");
        assert!(see(&[(1, "x"), (2, "<b>x</b>")]), "pasted, or its program closed");
        assert!(!see(&[(1, "x")]), "fewer formats");
        assert!(!see(&[(3, "x")]), "another format");
        assert!(!see(&[(1, "y")]));
        assert!(!see(&[(1, "x"), (2, "<b>x</b>")]), "only the one before counts");
        assert!(!see(&[(1, "ab"), (1, "c")]) && !see(&[(1, "a"), (1, "bc")]), "no running together");
    }

    #[test]
    fn captures_with_no_format_never_repeat_each_other() {
        let mut repeats = Repeats::default();
        assert!(!repeats.repeats([]));
        assert!(!repeats.repeats([]));
        assert!(!repeats.repeats([(1, &b"x"[..])]));
        assert!(!repeats.repeats([]));
        assert!(!repeats.repeats([(1, &b"x"[..])]), "another copy came between");
    }

    #[test]
    fn a_forgotten_capture_counts_again() {
        let mut repeats = Repeats::default();
        assert!(!repeats.repeats([(1, &b"x"[..])]));
        repeats.forget();
        assert!(!repeats.repeats([(1, &b"x"[..])]));
        assert!(repeats.repeats([(1, &b"x"[..])]));
    }
}
