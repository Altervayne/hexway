//! Glass: what lies behind a window, blurred, under the window's own drawing.
//!
//! A window with glass holds two trees. Its content stays the topmost
//! DirectComposition target it always is, and draws the tint, the rim and
//! everything on them. Under it a second target, of `Windows.UI.Composition`,
//! holds one sprite for each plate: the backdrop blurred, cut to the plate's
//! rounded shape, and to a circle taken out of its top edge when it has one. The two compositors commit apart, so nothing is animated on
//! either: every place and every opacity is set by hand on both, in the same
//! handler, once per composed frame. The same curve given to both parts them
//! by pixels.
//!
//! A window without glass has none of this: no compositor, no dispatcher
//! queue, no second target and no commit of its own.
//!
//! Using it, on the UI thread:
//!
//! - `GlassState::of` says whether glass may show, or solid and why. Whether
//!   a window has it is that window's own to say: draw its tint with
//!   `WindowSurface::glass_tint`, which is opaque without glass.
//! - One `GlassStudio` lasts as long as the thread's windows, and holds
//!   nothing until a window asks for glass. It is dropped after every
//!   `WindowSurface` and before the thread's COM apartment.
//! - `WindowSurface::set_glass` gives a translucent window its glass, or
//!   places it again: call it with the plates each frame draws, after a
//!   `resize` and before the `draw`. The same plates twice do nothing. A
//!   plate that grows is a new plate on each frame. Several plates on one
//!   window must not overlap.
//! - `WindowSurface::set_presence` slides and fades the glass with the
//!   content, once a frame clock steps it: while `step_presence` returns
//!   `Moving`, call it again at the next composed frame (`FrameBeat`). A
//!   window without glass needs no step.
//! - `WindowSurface::clear_glass` takes a window's glass away,
//!   `GlassStudio::clear` every window's, and `GlassStudio::let_go` ends the
//!   compositor, in a later handler.
//! - `rebind` leaves the glass alone: it hides until the next frame is drawn.
//! - A window the compositor refuses loses its glass, and every window does
//!   when the compositor itself is at fault. `GlassStudio::on_news` tells,
//!   from any call here, whether that call returned the error or not: draw
//!   the windows again when `take_changed` says so. A slide under way when
//!   the glass goes ends at its rest. Nothing is made for a refused window
//!   until `try_again`, from a later handler, and it then asks for its glass
//!   anew.

// Submodules.
#[cfg(test)]
mod bar_window_tests;
mod bite;
mod compositor;
#[cfg(test)]
mod cost_tests;
mod effect;
#[cfg(test)]
mod fake;
mod layer;
#[cfg(test)]
mod outline_tests;
mod plate;
mod refusals;
#[cfg(test)]
mod signal_tests;
mod state;
mod studio;
mod surface_glass;
#[cfg(test)]
mod test_stage;
#[cfg(test)]
mod window_tests;

pub use plate::{GlassBlur, GlassCorners, GlassPlate};
pub use state::{GlassFacts, GlassSignal, GlassState, SolidReason};
pub use surface_glass::GlassMotion;

/// The thread's glass, over Windows' own compositor.
pub type GlassStudio = studio::Studio<compositor::WindowsCompositor>;

/// One window's glass, over Windows' own compositor.
pub(super) type WindowGlass = surface_glass::SurfaceGlass<compositor::WindowsCompositor>;
