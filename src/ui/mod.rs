//! The user interface: the widgets, the bar that draws them, the bar's zone
//! layout, and the command hub. Stays windows-rs-free: drawing goes through the
//! safe `render::RenderContext`.

// Submodules.
mod bar;
mod hub;
mod layout;
mod widget;
mod widgets;

// Re-exported UI API consumed by `app`. The application builds the hub from
// config, translates platform key/pointer events into its ui-level input types,
// and draws it.
pub use bar::{Bar, PointerEvent};
pub use hub::{Hub, HubItem, HubKey, HubKeyEvent, HubPointerEvent};
pub use layout::band_thickness;
pub use widget::{QuickAction, WidgetAction};
