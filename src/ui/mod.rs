//! Widgets and the bar that draws them. Grows from M1; in M0 it holds a single
//! bar and the clock widget. Stays windows-rs-free: drawing goes through the
//! safe `render::RenderContext`.

// Submodules.
mod bar;
mod layout;
mod widget;
mod widgets;

// Re-exported UI API consumed by `app`.
pub use bar::{Bar, PointerEvent};
pub use widget::WidgetAction;
