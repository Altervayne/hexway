//! The windows built from the settings window's parts beside the settings
//! window itself: where each opens, the editor window, Hexpick's colour
//! history window and the converter window, with the tips of the last.

// Submodules.
mod colour_history;
mod converter;
mod converter_tip;
mod placement;
mod record_window;

pub(super) use converter_tip::ConverterTipSide;
pub(super) use placement::centred_client;
