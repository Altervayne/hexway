//! The signed-in account, read and never written: its display name, its
//! picture, the policies over its session actions, and what the power menu
//! may offer. Nothing here is printed or kept on disk.

// Submodules.
mod account_picture;
mod display_name;
mod power_offer;
mod session_policy;
mod user_sid;

pub use account_picture::{PictureStamp, account_picture_stamp, read_account_picture};
pub use display_name::{NameSteps, pick_display_name, read_display_name};
pub use power_offer::{PowerOffer, SleepOffer, read_power_offer};
pub(in crate::platform) use power_offer::hibernation_ready;
pub use session_policy::{SessionPlace, SessionPolicies, read_session_place, read_session_policies};
pub(in crate::platform) use display_name::account_name;
pub(in crate::platform) use user_sid::current_user_sid;
