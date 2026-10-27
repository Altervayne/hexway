//! Jump lists, pure std: the name Windows gives an app's list files, the
//! framing of its `.customDestinations-ms` file and each shell link's exact
//! extent in it, read under caps a hostile file cannot pass, the lists as
//! plain data, what a menu shows of them, and the last read of each app's.
//! The shell objects themselves are loaded and run in `platform`.

// Submodules.
mod app_id_hash;
mod bytes;
mod cache;
mod custom_destinations;
#[cfg(test)]
mod fixtures;
mod kept_files;
mod link_walk;
mod list;
mod sections;

pub use app_id_hash::app_id_hash;
pub use cache::JumpCache;
pub use custom_destinations::{Category, MOST_BYTES, parse};
pub use list::{CustomCategory, JumpIcon, JumpItem, JumpList, JumpTarget};
pub use kept_files::{FileRead, KeptFiles};
pub use sections::{Heading, JumpSection, SectionHeights, SectionRules, fit_sections, jump_sections};
