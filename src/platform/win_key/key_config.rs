//! What the Windows key hook may take, as the app sets it: plain data, split
//! from `rules` to keep that file within its line cap.

/// Which of the two switches takes what, and the apps that keep the key.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct WinKeyConfig {
    /// The Windows key alone opens Hexway's Start (`win_key = hexway`).
    pub open_start: bool,
    /// Win+1 to 9 (and Shift, Ctrl, Alt with them), Win+T and Win+B follow
    /// Hexway (`shortcuts = hexway`).
    pub shortcuts: bool,
    /// Win+X, alone, opens Hexway's Quick Link menu: with `shortcuts`, while
    /// a bar shows a Start button.
    pub quick_link: bool,
    /// Win+V, alone, opens Hexboard: with `shortcuts`, by its own switch and
    /// while Hexboard is added.
    pub clipboard: bool,
    /// The longest a held key waits before it repeats, in milliseconds, Filter
    /// Keys counted in: a chord key silent for longer was let go.
    pub repeat_wait: u16,
    /// The programs that keep the Windows key while they are in front,
    /// lower-cased: a full path or a file name.
    pub exclusions: Vec<String>,
}

impl WinKeyConfig {
    /// Whether either switch takes anything: when false the hook is passive.
    pub fn takes_anything(&self) -> bool {
        self.open_start || self.shortcuts
    }
}
