//! The account as the person sets it for Start: `[account]` and the one
//! normalization its name goes through. The Windows account's own name and
//! picture are never held here: no type in this module can carry them.

// Submodules.
mod account_keys;
mod account_layout;
mod alias;
#[cfg(test)]
mod account_tests;

pub use account_keys::{AccountLayer, AccountPicture, EffectiveAccount, Held, Shown};
pub(in crate::config) use account_keys::{
    KEY_ALIAS, KEY_LAYOUT, KEY_PICTURE, KEY_PICTURE_FOCUS, KEY_PICTURE_ZOOM, SECTION_ACCOUNT, read_account_section,
};
pub use account_layout::AccountLayout;
#[cfg_attr(not(test), expect(unused_imports, reason = "Start does not read the layout yet"))]
pub use account_layout::drawn_layout;
pub use alias::{ALIAS_CAP, normalize_alias};
