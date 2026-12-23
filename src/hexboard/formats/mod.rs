//! The clipboard formats read and written as bytes: device-independent
//! bitmaps (`dib`), file lists (`drop_files`) and HTML (`html_format`). A
//! block is whatever another program put on the clipboard: every read is
//! bounds-checked, and no size it states is trusted before it is compared with
//! the block.

// Submodules.
pub mod dib;
pub mod drop_files;
pub mod html_format;

/// Why a block is not read.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FormatError {
    /// It ends before what it states it holds.
    Truncated,
    Malformed,
    /// Well formed, in a variant that is not read.
    Unsupported,
    TooLarge,
}

/// The little-endian 16-bit word at `at`.
fn word(bytes: &[u8], at: usize) -> Result<u16, FormatError> {
    let end = at.checked_add(2).ok_or(FormatError::Truncated)?;
    let part = bytes.get(at..end).ok_or(FormatError::Truncated)?;
    Ok(u16::from_le_bytes([part[0], part[1]]))
}

/// The little-endian 32-bit word at `at`.
fn double_word(bytes: &[u8], at: usize) -> Result<u32, FormatError> {
    let high_at = at.checked_add(2).ok_or(FormatError::Truncated)?;
    Ok(u32::from(word(bytes, at)?) | u32::from(word(bytes, high_at)?) << 16)
}
