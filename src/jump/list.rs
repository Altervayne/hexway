//! An app's jump list as plain data: Windows' recent and frequent items, and
//! the categories of the app's own file, each item a title, what runs it and
//! where its icon comes from.
//! No shell object crosses a thread; an item is kept as the bytes the shell
//! rebuilds it from.

// -- Crate Imports --
use super::custom_destinations::KnownList;

/// What runs an item: a shell item by its absolute ID list, or a link as its
/// stream holds it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum JumpTarget {
    Item(Vec<u8>),
    Link(Vec<u8>),
}

/// Where an item's own icon comes from: a link's icon location, a file and
/// the index of the icon in it (a negative one a resource ID), or a shell
/// item, by its absolute ID list, whose icon its file type or folder gives.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub enum JumpIcon {
    Location { path: String, index: i32 },
    Item(Vec<u8>),
}

/// One item: the words it shows, what it runs, and its own icon, when it
/// has one.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct JumpItem {
    pub title: String,
    pub target: JumpTarget,
    pub icon: Option<JumpIcon>,
}

/// One category of the app's own file, its items read.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum CustomCategory {
    Named { name: String, items: Vec<JumpItem> },
    /// Windows' list, where the app placed it.
    Known(KnownList),
    Tasks(Vec<JumpItem>),
}

/// An app's jump list.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct JumpList {
    pub recent: Vec<JumpItem>,
    pub frequent: Vec<JumpItem>,
    /// The app's own file, in its order; empty when it has none.
    pub custom: Vec<CustomCategory>,
}
