//! Freezing the screens: each screen's pixels grabbed through GDI
//! (`screen_grab`), after the compositor has drawn Hexway's hidden surfaces
//! out of the desktop (`dwm_flush`).

// Submodules.
mod dwm_flush;
mod screen_grab;
