//! What the quick ring hears from outside its own window, which never has the
//! focus: the release of its shortcut and the keys that steer it (`keys_hook`,
//! a keyboard hook that lives only while a ring is open), and the mouse side
//! button or the click with keys held (`button_hook`, a mouse hook that lives
//! only while one of those settings is on). The rules that decide what is taken are pure (`rules`,
//! `button_rules`). What was heard waits in a queue the hook fills without a
//! lock (`queue`), and the host is woken by `shared::HEARD`. Each hook runs on
//! its own thread (`hook_thread`), decides in its callback and never says
//! which key was pressed. An app picked by the shortcut's release, a taken key
//! or a click comes to the front as it is; `button_hook` earns that right for
//! the side button's release as it hands it over.

// Submodules.
mod button_hook;
mod button_rules;
mod desktop_watch;
mod hook_thread;
mod key_id;
mod keys_hook;
mod opening_keys;
mod order;
#[cfg(test)]
mod probes;
mod queue;
mod rules;
mod shared;

pub use button_hook::RingButtonHook;
pub use keys_hook::RingKeysHook;

// -- Std Imports --
use std::time::Duration;

// -- Crate Imports --
use super::input::PhysicalPoint;
use crate::config::MouseChord;

/// A key an open ring takes from the app in front.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RingKey {
    Left,
    Right,
    Up,
    Down,
    Enter,
    Escape,
    Backspace,
    /// 1 to 8, from the top row or the number pad.
    Digit(u8),
}

/// The side button the setting gives the ring.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SideButton {
    Back,
    Forward,
}

/// What the settings give the ring by the mouse: a side button, a click with
/// keys held, both or neither.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct RingPresses {
    pub side: Option<SideButton>,
    pub click: Option<MouseChord>,
}

impl RingPresses {
    pub fn is_none(self) -> bool {
        self == RingPresses::default()
    }
}

/// Something heard for the ring. Positions are the pointer's on the virtual
/// desktop, in physical pixels.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RingInput {
    /// The main key of the shortcut came up, the pointer being where it says;
    /// `None` when that is not known.
    ShortcutReleased(Option<PhysicalPoint>),
    /// It was up before the hook was in: a tap, however late it is read. Over
    /// a window run as administrator Windows tells the hook nothing and reads
    /// every key as up: there this comes as the ring opens, whatever is held,
    /// and the true release is never heard.
    ShortcutWasUp,
    /// A first press of a ring key; its repeats are taken and not said.
    Key(RingKey),
    /// A press the ring does not take reached the app: the ring closes.
    OtherKey,
    ButtonDown(PhysicalPoint),
    /// The chosen click went down, its keys held.
    ClickDown(PhysicalPoint),
    ButtonUp(PhysicalPoint),
    /// The keys hook could not be installed or put back: no key is heard.
    Unheard,
    /// The mouse hook could not be installed or put back, or it was gone or
    /// another desktop was shown while a press it took was held: that press's
    /// release may have gone by unheard.
    ButtonUnheard,
}

/// What was heard and when, on the clock of `milliseconds_since_boot`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct RingHeard {
    pub at: Duration,
    pub input: RingInput,
}
