//! What the store asks of a key, so this layer stays free of the system's
//! calls and its tests free of the account's keys. The store only ever holds
//! the wrapped form of a key and a sealer made from it.

/// Why bytes were not sealed or opened.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SealError {
    /// The bytes are not what this key sealed for this context.
    NotAuthentic,
    /// The system refused, with its error code; it says nothing of the bytes.
    Failed(u32),
}

/// Why a wrapped key gave no sealer.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum KeyRefused {
    /// This account cannot unwrap it.
    Lost,
    /// The system could not answer now, with its error code.
    Failed(u32),
}

/// Seals and opens bytes with one key. The context names what is sealed and
/// where; opening under another one is `NotAuthentic`.
pub trait Sealer: Send {
    fn seal(&self, plain: &[u8], context: &[u8]) -> Result<Vec<u8>, SealError>;
    fn open(&self, sealed: &[u8], context: &[u8]) -> Result<Vec<u8>, SealError>;
}

/// A key just made: its wrapped form, the only one written, and its sealer.
pub struct MadeKey {
    pub wrapped: Vec<u8>,
    pub sealer: Box<dyn Sealer>,
}

/// Makes and unwraps keys.
pub trait KeyKeeper: Send {
    /// A new random key, or the system's error code.
    fn make(&self) -> Result<MadeKey, u32>;
    fn unwrap(&self, wrapped: &[u8]) -> Result<Box<dyn Sealer>, KeyRefused>;
}
