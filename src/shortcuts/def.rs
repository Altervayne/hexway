//! What a shortcut is, as the tables write it: who owns it, where it works,
//! which keys it answers, and whether a setting can change them. A global
//! shortcut's chord is a setting, read through `HotkeySetting` as every
//! settings file writes it, so the tables name where that setting lives and
//! its default rather than a chord of their own. A switch is the other kind
//! of global: its key is fixed, and a setting only turns it on or off.

// -- Crate Imports --
use crate::config::{HotkeySetting, SettingKey};
use crate::screen_tools::Mode;
use crate::screen_tools::SnapStage;

/// One shortcut. `id` is code-only and never stored.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct ShortcutDef {
    pub(crate) id: &'static str,
    pub(crate) owner: Owner,
    pub(crate) scope: Scope,
    /// The keys a fixed shortcut or a switch answers, each one alone; empty
    /// for a rebindable one, whose chord is its setting.
    pub(crate) keys: &'static [Combo],
    pub(crate) binding: Binding,
    /// Where a tool's or a window's hint list shows it; `None` when it is
    /// not shown.
    pub(crate) hint: Option<Hint>,
}

/// Who a shortcut belongs to: Hexway, a module, a hive or a routine. The
/// keys heard inside the ruler's and the picker's overlays are listed as
/// Hexpick's.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Owner {
    Hexway,
    Hexpick,
    Hexspan,
    /// Each hive's own, one per hive.
    Hives,
    /// Each routine's own, one per routine.
    Routines,
    Hexsnap,
    Hexboard,
}

/// Where a shortcut works.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Scope {
    /// Registered with Windows: it works from any app.
    Global,
    /// Heard only while a screen tool is open.
    Tool(ToolScope),
    /// Heard only while one of Hexway's own windows has the keyboard.
    Surface(Surface),
}

/// Which of Hexway's windows hears a surface key.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Surface {
    Start,
    Settings,
    /// The routine and hive editor window.
    Editor,
    /// The converter window.
    Converter,
    /// The Hexsnap editor over a recording.
    Video,
}

/// Which screen tool hears a tool key. `Both` is Hexpick's module's two,
/// Hexspan and Hexpick; Hexsnap's overlay hears only its own.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum ToolScope {
    Span,
    Pick,
    Both,
    Snap,
}

/// Whether a shortcut's keys can change, and where they are kept.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Binding {
    /// Written in code; listed, never rebound.
    Fixed,
    Rebindable(Rebindable),
    /// Fixed keys a setting turns on or off.
    Switch(Switch),
}

/// Fixed keys taken only while a setting kept in a settings file is on.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Switch {
    pub(crate) file: KeyFile,
    /// Whether it is on when no file sets it.
    pub(crate) default: bool,
}

/// A chord kept in a settings file.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Rebindable {
    pub(crate) file: KeyFile,
    /// The chord when no file sets one.
    pub(crate) default: HotkeySetting,
    /// The key `config.ini` can lock it with; `None` where it cannot.
    pub(crate) lock: Option<SettingKey>,
}

/// The settings file a rebindable chord or a switch is kept in.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum KeyFile {
    /// Hexway's `settings.ini`.
    Hexway,
    /// Hexpick's own `settings.ini`.
    Hexpick,
    /// Hexspan's own `settings.ini`.
    Hexspan,
    /// Hexsnap's own `settings.ini`.
    Hexsnap,
    /// Hexboard's own `settings.ini`.
    Hexboard,
}

/// A key with its modifiers, as a fixed shortcut answers it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Combo {
    pub(crate) mods: Mods,
    pub(crate) key: KeyRef,
    /// The key is found by its place on the keyboard, not by what the
    /// layout types: the top row's digits on AZERTY are `& e "`.
    pub(crate) by_place: bool,
}

impl Combo {
    /// `key` with no modifier.
    pub(crate) const fn bare(key: KeyRef) -> Combo {
        Combo { mods: Mods::NONE, key, by_place: false }
    }

    /// `key` with `mods` held.
    pub(crate) const fn with(mods: Mods, key: KeyRef) -> Combo {
        Combo { mods, key, by_place: false }
    }

    /// `key` found by its place.
    pub(crate) const fn by_place(key: KeyRef) -> Combo {
        Combo { mods: Mods::NONE, key, by_place: true }
    }
}

/// The modifiers held with a key.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Mods {
    pub(crate) control: bool,
    pub(crate) alt: bool,
    pub(crate) shift: bool,
}

impl Mods {
    pub(crate) const NONE: Mods = Mods { control: false, alt: false, shift: false };
    pub(crate) const CONTROL: Mods = Mods { control: true, alt: false, shift: false };
    pub(crate) const ALT: Mods = Mods { control: false, alt: true, shift: false };
    pub(crate) const SHIFT: Mods = Mods { control: false, alt: false, shift: true };
    pub(crate) const ALT_SHIFT: Mods = Mods { control: false, alt: true, shift: true };
    pub(crate) const CONTROL_SHIFT: Mods = Mods { control: true, alt: false, shift: true };
}

/// A key a fixed shortcut or a switch names.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum KeyRef {
    PrintScreen,
    Escape,
    Enter,
    Tab,
    Space,
    /// Any of the four arrow keys: they share one meaning in every tool.
    Arrows,
    /// The up and down arrows, which move through a list together.
    UpDown,
    Left,
    Right,
    /// F1 to F24.
    Function(u8),
    /// `+`, or `=` on the same key.
    Plus,
    Minus,
    /// An ASCII letter, upper case.
    Letter(u8),
    Digit(u8),
    /// Ctrl held alone.
    Control,
    PageUp,
    PageDown,
    Home,
    End,
}

/// A tool key's place in the hint list.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Hint {
    /// Lower is kept longer when the list is too wide; 0 is never dropped.
    pub(crate) priority: u8,
    /// The Hexspan modes it shows in; empty for every mode. Hexpick has no
    /// mode and shows it whatever this names.
    pub(crate) modes: &'static [Mode],
    /// Where Hexsnap's overlay stands when it shows; Hexspan's and Hexpick's
    /// hints name none.
    pub(crate) stages: &'static [SnapStage],
    /// Of those, where it is never dropped, whatever its priority.
    pub(crate) kept: &'static [SnapStage],
}
