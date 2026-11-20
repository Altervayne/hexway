//! The windows built from the settings window's parts beside the settings
//! window itself: where each opens, the editor window, Hexpick's colour
//! history window, the converter window, with the tips of the last, and the
//! modules history window.

// Submodules.
mod colour_history;
mod converter;
mod converter_tip;
mod module_history;
mod placement;
mod record_window;

pub(super) use converter_tip::{ConverterTipSide, tip_anchor};
pub(super) use placement::centred_client;
