//! Why the store did not read or write. No message holds anything copied, nor
//! the path of a file.

// -- Std Imports --
use std::io;

// -- Crate Imports --
use super::sealer::SealError;
use crate::config::write_lock::LockRefused;

/// What a clear that stopped half way could not take, the rest being gone.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ClearLeft {
    /// Files of some items, and the list.
    Items,
    /// The list as it was; its key was to stay.
    List,
    ListAndKey,
    Key,
}

/// Why a write changed nothing the store lists, but for a clear that stopped
/// half way.
#[derive(Debug)]
pub enum StoreError {
    Locked(LockRefused),
    /// A newer Hexboard wrote the store; this one only reads it.
    Newer,
    /// The key could not be asked for now, with the system's error code. It is
    /// not lost.
    KeyUnavailable(u32),
    /// The list was rebuilt without its pins and the person has not been told,
    /// so nothing is cleared around the pins.
    NotAcknowledged,
    /// The store, or a folder in it, is a link, and nothing is cleared through
    /// one.
    Linked,
    /// A file is there and could not be read, so nothing is judged from it.
    Unreadable(io::Error),
    /// A store whose key is lost could not be moved aside, so it is kept.
    NotSetAside(io::Error),
    NotWritten(io::Error),
    ClearedInPart(ClearLeft),
    /// The system did not seal, with its error code.
    NotSealed(u32),
    /// More than one item's file holds.
    TooLarge,
    /// A format of the item contradicts itself.
    Unfit,
}

impl std::fmt::Display for StoreError {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            StoreError::Locked(refused) => write!(formatter, "{refused}"),
            StoreError::Newer => formatter.write_str("a newer version wrote it; it is kept as it is"),
            StoreError::NotAcknowledged => formatter.write_str("its pins were lost and nobody was told yet"),
            StoreError::Linked => formatter.write_str("one of its folders is a link to another place"),
            StoreError::KeyUnavailable(code) => write!(formatter, "its key could not be read now (error 0x{code:08X})"),
            StoreError::Unreadable(error) => write!(formatter, "a file could not be read ({error}); it is kept as it is"),
            StoreError::NotSetAside(error) => write!(formatter, "the unreadable history could not be moved aside ({error})"),
            StoreError::NotWritten(error) => write!(formatter, "a file could not be written ({error})"),
            StoreError::ClearedInPart(_) => formatter.write_str("only a part of it was erased"),
            StoreError::NotSealed(code) => write!(formatter, "it could not be encrypted (error 0x{code:08X})"),
            StoreError::TooLarge => formatter.write_str("the item is too large"),
            StoreError::Unfit => formatter.write_str("a format of the item does not hold what it states"),
        }
    }
}

impl From<SealError> for StoreError {
    fn from(error: SealError) -> StoreError {
        match error {
            SealError::Failed(code) => StoreError::NotSealed(code),
            SealError::NotAuthentic => StoreError::NotSealed(0),
        }
    }
}

/// Why an item's thumbnail or content was not read.
#[derive(Debug)]
pub enum BlobError {
    /// Its file is gone.
    Missing,
    /// Its file is not what was sealed for it.
    Damaged,
    /// A newer Hexboard wrote its file, or what it holds.
    Newer,
    /// The store's key is lost, or there is none.
    NoKey,
    /// Its file could not be read now.
    Unreadable(io::Error),
    /// The key or the cipher could not be used now, with the error code.
    Unavailable(u32),
}

impl std::fmt::Display for BlobError {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            BlobError::Missing => formatter.write_str("the item's file is gone"),
            BlobError::Damaged => formatter.write_str("the item's file is damaged"),
            BlobError::Newer => formatter.write_str("a newer version wrote the item's file"),
            BlobError::NoKey => formatter.write_str("the history's key does not open for this account"),
            BlobError::Unreadable(error) => write!(formatter, "the item's file could not be read ({error})"),
            BlobError::Unavailable(code) => write!(formatter, "the item could not be decrypted now (error 0x{code:08X})"),
        }
    }
}

impl From<SealError> for BlobError {
    fn from(error: SealError) -> BlobError {
        match error {
            SealError::NotAuthentic => BlobError::Damaged,
            SealError::Failed(code) => BlobError::Unavailable(code),
        }
    }
}
