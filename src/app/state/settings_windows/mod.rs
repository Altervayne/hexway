//! The windows built from the settings window's parts beside the settings
//! window itself: where each opens, the editor window, Hexpick's colour
//! history window and the converter window.

// Submodules.
mod colour_history;
mod converter;
mod placement;
mod record_window;

pub(super) use placement::centred_client;
