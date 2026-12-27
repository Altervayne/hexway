//! How an uninstall ended, as its last page says it.

/// Where the person's settings are after an uninstall.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum SettingsEnd {
    Kept,
    Recycled,
    /// The folders the Recycle Bin would not take, which stay.
    NotRecycled(Vec<String>),
}

/// What an uninstall did to the Windows taskbar.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TaskbarEnd {
    /// It had never been hidden: nothing is said.
    Unchanged,
    Back,
    /// It is back, but its auto-hide could not be put back as it was.
    AutoHideNotBack,
}

/// What an uninstall left as it was, beyond the settings.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct LeftBehind {
    /// The install folder, when it stays: it holds files Hexway did not
    /// put there, or links it never follows.
    pub folder: Option<String>,
    /// Start with Windows runs another program, left alone.
    pub other_sign_in: bool,
    /// Hexboard's settings, which stay, still say to record.
    pub recording: bool,
}
