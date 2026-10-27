//! Checked reads over a file's bytes: every read is a `get`, so an offset or
//! a length past the end, or one that overflows, reads as nothing.

/// The `count` bytes at `at`, when all of them are there.
pub(super) fn take(bytes: &[u8], at: usize, count: usize) -> Option<&[u8]> {
    bytes.get(at..at.checked_add(count)?)
}

/// The little-endian u16 at `at`.
pub(super) fn word_at(bytes: &[u8], at: usize) -> Option<u16> {
    let read = take(bytes, at, 2)?;
    Some(u16::from_le_bytes([read[0], read[1]]))
}

/// The little-endian u32 at `at`.
pub(super) fn double_at(bytes: &[u8], at: usize) -> Option<u32> {
    let read = take(bytes, at, 4)?;
    Some(u32::from_le_bytes([read[0], read[1], read[2], read[3]]))
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::{double_at, take, word_at};

    #[test]
    fn a_read_past_the_end_or_overflowing_reads_as_nothing() {
        let bytes = [1, 0, 2, 0, 0, 0];
        assert_eq!((word_at(&bytes, 0), double_at(&bytes, 2)), (Some(1), Some(2)));
        assert_eq!(word_at(&bytes, 5), None, "one byte short");
        assert_eq!(double_at(&bytes, 3), None);
        assert_eq!(take(&bytes, usize::MAX, 2), None, "an offset that overflows");
        assert_eq!(take(&bytes, 2, usize::MAX), None, "a length that overflows");
    }
}
