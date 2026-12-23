//! Tagged records, the plain form inside every sealed part: a 16-bit tag, a
//! 32-bit length, then the value, little-endian. A reader passes over a tag it
//! does not know, so a build can add one without breaking another.

/// The bytes before a record's value.
const RECORD_HEADER: usize = 6;

/// A length that passes the end of what holds it, or a value of a wrong shape.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct Malformed;

/// A record kept as it was read, for the rewrite.
#[derive(Clone, PartialEq, Eq)]
pub(super) struct Record {
    pub(super) tag: u16,
    pub(super) value: Vec<u8>,
}

impl std::fmt::Debug for Record {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(formatter, "Record({}, {} bytes)", self.tag, self.value.len())
    }
}

/// Add a record to `out`; refused when the value is too long for its length.
pub(super) fn push(out: &mut Vec<u8>, tag: u16, value: &[u8]) -> Result<(), Malformed> {
    let length = u32::try_from(value.len()).map_err(|_| Malformed)?;
    out.extend(tag.to_le_bytes());
    out.extend(length.to_le_bytes());
    out.extend_from_slice(value);
    Ok(())
}

/// The records of `bytes`, which they must fill exactly.
pub(super) fn records(mut bytes: &[u8]) -> Result<Vec<(u16, &[u8])>, Malformed> {
    let mut found = Vec::new();
    while !bytes.is_empty() {
        let (header, rest) = bytes.split_at_checked(RECORD_HEADER).ok_or(Malformed)?;
        let tag = u16::from_le_bytes([header[0], header[1]]);
        let length = u32::from_le_bytes([header[2], header[3], header[4], header[5]]);
        let length = usize::try_from(length).map_err(|_| Malformed)?;
        let (value, rest) = rest.split_at_checked(length).ok_or(Malformed)?;
        found.push((tag, value));
        bytes = rest;
    }
    Ok(found)
}

/// `value` as an array of exactly `N` bytes.
pub(super) fn array<const N: usize>(value: &[u8]) -> Result<[u8; N], Malformed> {
    value.try_into().map_err(|_| Malformed)
}

/// `value` as text.
pub(super) fn text(value: &[u8]) -> Result<String, Malformed> {
    std::str::from_utf8(value).map(str::to_owned).map_err(|_| Malformed)
}
