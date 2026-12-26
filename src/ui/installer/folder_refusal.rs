//! Why the folder Hexway would go in is refused, and the refusal the window
//! shows under the line that says where Hexway goes.

/// Why a folder cannot hold Hexway, the first reason that applies.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FolderRefusal {
    Network,
    /// A removable, optical or missing drive, or one Windows does not count
    /// as fixed.
    Removable,
    /// The drive cannot keep a second name of a file, which an update needs.
    HardLinks,
    /// Program Files or Windows.
    Administrator,
    /// A folder every account shares.
    Shared,
    /// An empty folder outside the person's profile that Setup did not
    /// make: its access list may let other accounts in.
    MadeElsewhere,
    /// A name the record cannot keep, or a link could read as a variable.
    BadName,
    /// A folder whose place cannot be read.
    CannotReach,
    /// Hexway's own data folders.
    Settings,
    /// The roaming application data, which follows the account.
    Roams,
    /// Where programs running at low integrity write.
    LowRights,
    Temp,
    OneDrive,
    /// The profile itself, or its desktop, documents or downloads.
    OwnFiles,
    OtherProgram,
    /// Another account's profile.
    OtherAccount,
    NotWritable,
    /// The folder Hexway would go in holds files already.
    NotEmpty,
    Link,
    TooLong,
}

/// A refusal under the line that says where Hexway goes.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FolderRefused {
    pub refusal: FolderRefusal,
    /// The folder Hexway would have gone in, in full.
    pub folder: String,
    /// The refused folder is the one shown: Install waits for another.
    pub shown: bool,
}
