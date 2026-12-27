//! The chords the Windows key hook can take and the chord key it holds back
//! while Win is down: plain data, split from `rules` to keep that file within
//! its line cap.

pub(super) const VK_B: u32 = 0x42;
pub(super) const VK_T: u32 = 0x54;
pub(super) const VK_V: u32 = 0x56;
pub(super) const VK_X: u32 = 0x58;
pub(super) const DIGIT_BASE: u32 = 0x31;

/// The modifiers held with a taken chord, at the chord key's press.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct WinChordMods {
    pub shift: bool,
    pub control: bool,
    pub alt: bool,
}

/// What a taken chord asks of the app.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum WinChord {
    /// A solo Win tap: open (or toggle) Hexway's Start.
    Start,
    /// Win+number, with the modifiers held at the digit's press.
    Number(u8, WinChordMods),
    /// Win+B: the tray's keyboard panel.
    Tray,
    /// Win+T: Start's Windows section.
    Taskbar,
    /// Win+X, alone: the Quick Link menu on Start.
    QuickLink,
    /// Win+V, alone: the clipboard history's panel.
    ClipboardHistory,
}

/// A chord key swallowed while Win is held.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum PendingKey {
    Digit(u8),
    Tray,
    Taskbar,
    QuickLink,
    ClipboardHistory,
}

impl PendingKey {
    pub(super) fn vk(self) -> u32 {
        match self {
            PendingKey::Digit(number) => DIGIT_BASE + u32::from(number) - 1,
            PendingKey::Tray => VK_B,
            PendingKey::Taskbar => VK_T,
            PendingKey::QuickLink => VK_X,
            PendingKey::ClipboardHistory => VK_V,
        }
    }
}
