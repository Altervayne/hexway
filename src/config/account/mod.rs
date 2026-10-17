//! The account as the person sets it for Start: `[account]` and the one
//! normalization its name goes through. The Windows account's own name and
//! picture are never held here: no type in this module can carry them.

// Submodules.
mod account_keys;
mod alias;
#[cfg(test)]
mod account_tests;

pub use account_keys::{AccountLayer, AccountPicture, EffectiveAccount, Held, Shown};
pub(in crate::config) use account_keys::{
    KEY_ALIAS, KEY_PICTURE, KEY_PICTURE_FOCUS, KEY_PICTURE_ZOOM, SECTION_ACCOUNT, read_account_section,
};
pub use alias::{ALIAS_CAP, normalize_alias};
