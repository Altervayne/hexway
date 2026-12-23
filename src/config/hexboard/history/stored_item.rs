//! An item as the store writes it, in the index and in the header of its own
//! file: one tagged field each. A field this build does not know is kept with
//! the item and written back.

// -- Crate Imports --
use super::tagged::{Malformed, Record, array, push, records, text};
use crate::hexboard::{Item, Kind};

const TAG_ID: u16 = 1;
const TAG_KIND: u16 = 2;
const TAG_KEY: u16 = 3;
const TAG_COPIED: u16 = 4;
const TAG_USED: u16 = 5;
const TAG_COPIES: u16 = 6;
const TAG_SOURCE: u16 = 7;
const TAG_PINNED: u16 = 8;
const TAG_BYTES: u16 = 9;
const TAG_HEAD: u16 = 10;
/// One file name; repeated, in order.
const TAG_NAME: u16 = 11;
const TAG_DIMENSIONS: u16 = 12;

const KINDS: [Kind; 6] = [Kind::Text, Kind::Rich, Kind::Image, Kind::Files, Kind::Link, Kind::Colour];

/// The number of a kind on disk. They never change.
fn number_of(kind: Kind) -> u8 {
    match kind {
        Kind::Text => 1,
        Kind::Rich => 2,
        Kind::Image => 3,
        Kind::Files => 4,
        Kind::Link => 5,
        Kind::Colour => 6,
    }
}

/// The fields of `item`, then `others` as they were read.
pub(super) fn encode(item: &Item, others: &[Record]) -> Result<Vec<u8>, Malformed> {
    let mut out = Vec::new();
    push(&mut out, TAG_ID, &item.id.to_le_bytes())?;
    push(&mut out, TAG_KIND, &[number_of(item.kind)])?;
    push(&mut out, TAG_KEY, &item.key)?;
    push(&mut out, TAG_COPIED, &item.copied.to_le_bytes())?;
    push(&mut out, TAG_USED, &item.used.to_le_bytes())?;
    push(&mut out, TAG_COPIES, &item.copies.to_le_bytes())?;
    if let Some(source) = &item.source {
        push(&mut out, TAG_SOURCE, source.as_bytes())?;
    }
    push(&mut out, TAG_PINNED, &[u8::from(item.pinned)])?;
    push(&mut out, TAG_BYTES, &item.bytes.to_le_bytes())?;
    push(&mut out, TAG_HEAD, item.head.as_bytes())?;
    for name in &item.names {
        push(&mut out, TAG_NAME, name.as_bytes())?;
    }
    if let Some((width, height)) = item.dimensions {
        let mut value = width.to_le_bytes().to_vec();
        value.extend(height.to_le_bytes());
        push(&mut out, TAG_DIMENSIONS, &value)?;
    }
    for other in others {
        push(&mut out, other.tag, &other.value)?;
    }
    Ok(out)
}

/// The item of `bytes` and the fields not known here.
pub(super) fn decode(bytes: &[u8]) -> Result<(Item, Vec<Record>), Malformed> {
    let (mut id, mut kind, mut key, mut copied, mut used) = (None, None, None, None, None);
    let (mut copies, mut source, mut pinned, mut size) = (1, None, false, 0);
    let (mut head, mut names, mut dimensions, mut others) = (String::new(), Vec::new(), None, Vec::new());
    for (tag, value) in records(bytes)? {
        match tag {
            TAG_ID => id = Some(u64::from_le_bytes(array(value)?)),
            TAG_KIND => {
                let [number] = array(value)?;
                kind = KINDS.into_iter().find(|kind| number_of(*kind) == number);
            }
            TAG_KEY => key = Some(array(value)?),
            TAG_COPIED => copied = Some(u64::from_le_bytes(array(value)?)),
            TAG_USED => used = Some(u64::from_le_bytes(array(value)?)),
            TAG_COPIES => copies = u32::from_le_bytes(array(value)?),
            TAG_SOURCE => source = Some(text(value)?),
            TAG_PINNED => pinned = array::<1>(value)? != [0],
            TAG_BYTES => size = u64::from_le_bytes(array(value)?),
            TAG_HEAD => head = text(value)?,
            TAG_NAME => names.push(text(value)?),
            TAG_DIMENSIONS => {
                let [a, b, c, d, e, f, g, h] = array(value)?;
                dimensions = Some((u32::from_le_bytes([a, b, c, d]), u32::from_le_bytes([e, f, g, h])));
            }
            _ => others.push(Record { tag, value: value.to_vec() }),
        }
    }
    let item = Item {
        id: id.ok_or(Malformed)?,
        kind: kind.ok_or(Malformed)?,
        key: key.ok_or(Malformed)?,
        copied: copied.ok_or(Malformed)?,
        used: used.ok_or(Malformed)?,
        copies,
        source,
        pinned,
        bytes: size,
        head,
        names,
        dimensions,
    };
    Ok((item, others))
}
