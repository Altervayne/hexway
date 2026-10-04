//! Widgets and the bar that draws them. Grows from M1; in M0 it holds a single
//! bar and the clock widget. Stays windows-rs-free: drawing goes through the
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
pub use widget::{QuickAction, WidgetAction};
