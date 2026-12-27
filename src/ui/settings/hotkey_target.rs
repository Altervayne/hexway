//! Which hotkey a row records: one of Hexway's own, a screen tool's, or a
//! hive's or routine's by its id.

/// Which hotkey a row records.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum HotkeyTarget {
    Start,
    PutBack,
    Quiet,
    /// The tray's keyboard panel's.
    Tray,
    /// The step through the top bar, the shelf and the dock.
    DockStep,
    /// The modules' history's.
    History,
    /// The quick ring's.
    QuickRing,
    /// The two screen tools', kept in Hexpick's file: Hexspan's and Hexpick's.
    Measure,
    Pick,
    /// Hexsnap's, kept in its own file.
    Snap,
    /// Hexboard's, kept in its own file.
    Clipboard,
    /// A hive's, by its id.
    Hive(String),
    /// A routine's, by its id.
    Routine(String),
}
