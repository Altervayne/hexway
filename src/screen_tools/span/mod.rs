//! Hexspan, the screen ruler's logic: the edge finder (`edges`), Spacing,
//! Line and Box with their snapping and the one-screen rule (`measure`), the
//! two units (`units`), and the text a measurement copies (`copy_text`).

// Submodules.
pub(super) mod copy_text;
pub(super) mod edges;
pub(super) mod measure;
pub(super) mod units;
