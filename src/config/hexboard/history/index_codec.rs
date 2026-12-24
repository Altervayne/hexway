//! `index.hbx`: the letters `HXBX`, a 16-bit schema, the 8-bit classifier
//! version, then one sealed body of tagged records: an item, a deleted item
//! whose file is still there, one set aside as damaged and when, the limits last
//! applied, the clock's marks, or that the list was rebuilt and nobody was told
//! yet. The bytes before the body are its context, so a change to them does
//! not open. The schema rises only for a change an older build must not write
//! over.

// -- Crate Imports --
use super::contents::{
    ClockMarks, ClockMove, Contents, Entry, StoreCondition, TAG_APPLIED, TAG_ASIDE, TAG_CLOCK, TAG_CLOCK_RUN, TAG_DELETED,
    TAG_ITEM, TAG_REBUILT,
};
use super::outcome::StoreError;
use super::sealer::{SealError, Sealer};
use super::stored_item::decode as decode_item;
use super::tagged::{Malformed, Record, array, records};
use crate::hexboard::Limits;

const MAGIC: &[u8; 4] = b"HXBX";
const SCHEMA: u16 = 1;
pub(super) const PREFIX_BYTES: usize = 7;

/// The bytes of the index of `contents`.
pub(super) fn encode(contents: &Contents, sealer: &dyn Sealer) -> Result<Vec<u8>, StoreError> {
    let mut out = prefix(SCHEMA, contents.classifier);
    let body = contents.body().map_err(|_| StoreError::TooLarge)?;
    out.extend(sealer.seal(&body, &prefix(SCHEMA, contents.classifier))?);
    Ok(out)
}

fn prefix(schema: u16, classifier: u8) -> Vec<u8> {
    let mut bytes = MAGIC.to_vec();
    bytes.extend(schema.to_le_bytes());
    bytes.push(classifier);
    bytes
}

/// Whether the file starting with `bytes` states a schema past this build's.
pub(super) fn is_newer(bytes: &[u8]) -> bool {
    stated(bytes).is_some_and(|(schema, _)| schema > SCHEMA)
}

/// The schema and the classifier `bytes` states.
fn stated(bytes: &[u8]) -> Option<(u16, u8)> {
    match bytes.get(..PREFIX_BYTES)? {
        [magic @ .., low, high, classifier] if magic == MAGIC => Some((u16::from_le_bytes([*low, *high]), *classifier)),
        _ => None,
    }
}

/// Whether `sealer` opens the index of `bytes`; the error as in `decode`.
pub(super) fn opens(bytes: &[u8], sealer: &dyn Sealer) -> Result<bool, u32> {
    let Some((prefix, sealed)) = bytes.split_at_checked(PREFIX_BYTES) else {
        return Ok(false);
    };
    match sealer.open(sealed, prefix) {
        Ok(_) => Ok(true),
        Err(SealError::NotAuthentic) => Ok(false),
        Err(SealError::Failed(code)) => Err(code),
    }
}

/// The contents of `bytes`; `None` when they are damaged. A newer index gives
/// the items that read, and none when it does not open: that is no damage.
/// The error is the system's code when the cipher could not be used.
pub(super) fn decode(bytes: &[u8], sealer: &dyn Sealer) -> Result<Option<Contents>, u32> {
    let Some((schema, classifier)) = stated(bytes).filter(|(schema, _)| *schema > 0) else {
        return Ok(None);
    };
    let (prefix, sealed) = bytes.split_at(PREFIX_BYTES);
    let body = match sealer.open(sealed, prefix) {
        Ok(body) => read_body(&body).ok(),
        Err(SealError::NotAuthentic) => None,
        Err(SealError::Failed(code)) => return Err(code),
    };
    let newer = schema > SCHEMA;
    let read = body.map(|mut contents| {
        contents.classifier = classifier;
        if newer {
            contents.condition = StoreCondition::Newer;
        }
        contents
    });
    Ok(read.or_else(|| newer.then(|| Contents::holding_nothing(StoreCondition::Newer))))
}

/// What a body holds. A record of another tag, and an item this build cannot
/// read, are kept as they are.
fn read_body(body: &[u8]) -> Result<Contents, Malformed> {
    let mut contents = Contents::holding_nothing(StoreCondition::Read);
    for (tag, value) in records(body)? {
        match (tag, value) {
            (TAG_REBUILT, _) => contents.condition = StoreCondition::Rebuilt,
            (TAG_DELETED, _) => {
                contents.deleted.insert(u64::from_le_bytes(array(value)?));
            }
            (TAG_APPLIED, _) => {
                let [a, b, c, d, e, f, g, h, bytes @ ..] = array::<16>(value)?;
                contents.applied = Some(Limits {
                    max_items: u32::from_le_bytes([a, b, c, d]),
                    max_age_days: u32::from_le_bytes([e, f, g, h]),
                    max_total_bytes: u64::from_le_bytes(bytes),
                });
            }
            (TAG_CLOCK, _) => {
                let (seen, before) = two(value)?;
                let before = (before > 0).then_some(before);
                contents.clock = Some(ClockMarks { seen, before, right_for: 0, moved: None });
            }
            (TAG_CLOCK_RUN, _) => {
                let bytes = array::<24>(value)?;
                let (at, ran) = two(&bytes[8..])?;
                if let Some(clock) = &mut contents.clock {
                    clock.right_for = u64::from_le_bytes(array(&bytes[..8])?);
                    clock.moved = (at > 0).then_some(ClockMove { at, ran });
                }
            }
            (TAG_ASIDE, _) => {
                contents.aside.extend([two(value)?]);
            }
            _ => match decode_item(value) {
                Ok((item, unknown)) if tag == TAG_ITEM => contents.entries.push(Entry::new(item, unknown)),
                _ => contents.others.push(Record { tag, value: value.to_vec() }),
            },
        }
    }
    Ok(contents)
}

/// The two numbers `value` holds.
fn two(value: &[u8]) -> Result<(u64, u64), Malformed> {
    let [first @ .., _, _, _, _, _, _, _, _] = array::<16>(value)?;
    Ok((u64::from_le_bytes(first), u64::from_le_bytes(array(&value[8..])?)))
}
