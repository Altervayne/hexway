//! What makes an update one of Hexway's: the signature over the words of a
//! release, checked with the public keys built in, and Setup's size and hash,
//! read through a handle that keeps the file as it is until Setup starts.

// Submodules.
mod held_setup;
mod public_keys;
mod signature;

pub use held_setup::{HeldSetup, HoldRefused};
pub use public_keys::REHEARSAL;
pub use signature::update_signature_holds;
