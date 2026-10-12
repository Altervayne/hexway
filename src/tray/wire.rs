//! Reading the payload's bytes: little-endian words, a GUID and wide
//! character arrays at fixed offsets, each read only when every byte it
//! needs arrived, and the kind of payload `dwData` names.

/// The signature every icon and rect payload starts with.
pub(super) const SIGNATURE: u32 = 0x3475_3423;
/// The most bytes a payload may bring; anything larger is refused unread.
pub(super) const MOST_PAYLOAD_BYTES: usize = 8 * 1024;

/// What a tray `WM_COPYDATA` carries, by its `dwData`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum PayloadKind {
    /// An appbar message from another appbar, meant for Explorer.
    Appbar,
    /// An icon's add, change, delete, focus or version.
    Icon,
    /// `Shell_NotifyIconGetRect`: where an icon is.
    IconRect,
}

/// The payload `dw_data` names, or `None` for one the tray never answers.
pub(crate) fn payload_kind(dw_data: usize) -> Option<PayloadKind> {
    match dw_data {
        0 => Some(PayloadKind::Appbar),
        1 => Some(PayloadKind::Icon),
        3 => Some(PayloadKind::IconRect),
        _ => None,
    }
}

/// The little-endian word at `offset`, when all four bytes are there.
pub(super) fn word_at(bytes: &[u8], offset: usize) -> Option<u32> {
    let end = offset.checked_add(4)?;
    let slice = bytes.get(offset..end)?;
    Some(u32::from_le_bytes([slice[0], slice[1], slice[2], slice[3]]))
}

/// The GUID at `offset` as one number, its sixteen bytes in wire order;
/// `None` when the bytes are short or the GUID is nil.
pub(super) fn guid_at(bytes: &[u8], offset: usize) -> Option<u128> {
    let end = offset.checked_add(16)?;
    let slice = bytes.get(offset..end)?;
    let mut raw = [0u8; 16];
    raw.copy_from_slice(slice);
    let guid = u128::from_le_bytes(raw);
    (guid != 0).then_some(guid)
}

/// The wide characters of an array of `count` at `offset`, up to its first
/// NUL or its end, never past either; `None` when the array did not arrive
/// whole.
pub(super) fn wide_at(bytes: &[u8], offset: usize, count: usize) -> Option<Vec<u16>> {
    let end = offset.checked_add(count.checked_mul(2)?)?;
    let slice = bytes.get(offset..end)?;
    Some(
        slice
            .chunks_exact(2)
            .map(|pair| u16::from_le_bytes([pair[0], pair[1]]))
            .take_while(|unit| *unit != 0)
            .collect(),
    )
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::{PayloadKind, guid_at, payload_kind, wide_at, word_at};

    #[test]
    fn a_read_past_the_end_is_none_never_a_panic() {
        let bytes = [1, 0, 0, 0, 2, 0];
        assert_eq!(word_at(&bytes, 0), Some(1));
        assert_eq!(word_at(&bytes, 3), None);
        assert_eq!(word_at(&bytes, usize::MAX - 1), None);
        assert_eq!(guid_at(&bytes, 0), None);
        assert_eq!(wide_at(&bytes, 4, 2), None, "the array did not arrive whole");
        assert_eq!(wide_at(&bytes, 4, usize::MAX), None);
    }

    #[test]
    fn a_string_ends_at_its_first_nul_or_its_array() {
        let bytes = [b'H', 0, b'i', 0, 0, 0, b'X', 0];
        assert_eq!(wide_at(&bytes, 0, 4), Some(vec![u16::from(b'H'), u16::from(b'i')]));
        let unterminated = [b'A', 0, b'B', 0];
        assert_eq!(wide_at(&unterminated, 0, 2), Some(vec![u16::from(b'A'), u16::from(b'B')]));
    }

    #[test]
    fn a_nil_guid_reads_as_none() {
        assert_eq!(guid_at(&[0; 16], 0), None);
        let mut one = [0u8; 16];
        one[15] = 0x80;
        assert_eq!(guid_at(&one, 0), Some(0x80 << 120));
    }

    #[test]
    fn only_the_three_known_payloads_are_answered() {
        assert_eq!(payload_kind(0), Some(PayloadKind::Appbar));
        assert_eq!(payload_kind(1), Some(PayloadKind::Icon));
        assert_eq!(payload_kind(3), Some(PayloadKind::IconRect));
        for other in [2, 4, 5, usize::MAX] {
            assert_eq!(payload_kind(other), None);
        }
    }
}
