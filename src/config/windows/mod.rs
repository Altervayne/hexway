//! The window list's side of `settings.ini` and `config.ini`: the
//! `[window_list]` keys and a monitor section's own scope.

// Submodules.
mod pin;
mod pin_edits;
mod window_list_keys;
mod window_list_vocabulary;

#[cfg(test)]
pub(in crate::config) use pin::PIN_KEYS;
pub(in crate::config) use pin::read_pins;
pub use pin::{PinRecord, made_pin_trust, untrusted_pin};
#[cfg(test)]
pub use pin_edits::pin_to_bar;
pub use pin_edits::{PinStep, pin_from_menu, pinned_id, retarget_record, same_target_text, unpin_from_bar};
pub use window_list_keys::{EffectiveWindowList, WindowListLayer};
pub use window_list_vocabulary::{BarAlignment, WindowButtons, WindowExpand, WindowGrouping, WindowScope};
pub(in crate::config) use window_list_keys::{
    KEY_ALIGNMENT, KEY_BUTTONS, KEY_EXPAND_WINDOWS, KEY_GROUPING, KEY_MINIMIZED_PREVIEWS, KEY_PREVIEW_DELAY,
    KEY_PREVIEWS, KEY_SCOPE, KEY_SHOW_PINS, KEY_WINDOW_SCOPE, SECTION_WINDOW_LIST,
    read_window_list_section,
};
