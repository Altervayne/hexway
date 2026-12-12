//! `Shell_NotifyIconGetRect` (`dwData` 3): the signature, which part of the
//! rect is asked, then the icon's identifier (its size, 32; a zero word; the
//! owner window as a 32-bit value; its id; its GUID). Shell32 asks twice,
//! the size first, and builds the rect from both replies, each two 16-bit
//! halves of one word.

// -- Crate Imports --
use super::admission::Refusal;
use super::wire::{MOST_PAYLOAD_BYTES, SIGNATURE, guid_at, word_at};

/// The request's size as it arrives.
pub(super) const REQUEST_SIZE: usize = 40;
/// The identifier's own size, as it says.
const IDENTIFIER_SIZE: u32 = 32;
/// Where the identifier's GUID sits.
pub(super) const GUID_AT: usize = 24;

/// Which half of the rect a request asks for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum RectPart {
    /// The left and top corner.
    Position,
    /// The width and height.
    Size,
}

/// One rect request.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct RectRequest {
    pub(crate) part: RectPart,
    pub(crate) owner: u32,
    pub(crate) uid: u32,
    pub(crate) guid: Option<u128>,
}

/// Decode a rect payload of `bytes`, or say why it is refused.
pub(crate) fn decode_rect_request(bytes: &[u8]) -> Result<RectRequest, Refusal> {
    if bytes.len() < REQUEST_SIZE || bytes.len() > MOST_PAYLOAD_BYTES {
        return Err(Refusal::Size);
    }
    if word_at(bytes, 0) != Some(SIGNATURE) {
        return Err(Refusal::Signature);
    }
    let part = match word_at(bytes, 4) {
        Some(1) => RectPart::Position,
        Some(2) => RectPart::Size,
        _ => return Err(Refusal::Command),
    };
    if word_at(bytes, 8) != Some(IDENTIFIER_SIZE) {
        return Err(Refusal::Size);
    }
    Ok(RectRequest {
        part,
        owner: word_at(bytes, 16).ok_or(Refusal::Size)?,
        uid: word_at(bytes, 20).ok_or(Refusal::Size)?,
        guid: guid_at(bytes, GUID_AT),
    })
}

/// The reply to a request for `part` of the rect from `(left, top)` to
/// `(right, bottom)` in screen pixels: the low half the first value, the
/// high half the second, each its low 16 bits.
pub(crate) fn rect_reply(part: RectPart, (left, top, right, bottom): (i32, i32, i32, i32)) -> u32 {
    let (low, high) = match part {
        RectPart::Position => (left, top),
        RectPart::Size => (right - left, bottom - top),
    };
    (low as u32 & 0xFFFF) | ((high as u32 & 0xFFFF) << 16)
}
