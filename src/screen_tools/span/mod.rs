//! Hexspan, the screen ruler's logic: the edge finder (`edges`), Spacing,
//! Line and Box with their snapping and the one-screen rule (`measure`), the
//! two units (`units`), the text a measurement copies (`copy_text`), the
//! tool that folds a session's gestures into them (`span_tool`), and what it
//! shows of a measurement (`shown`).

// Submodules.
pub(super) mod copy_text;
pub(super) mod edges;
pub(super) mod measure;
pub(super) mod shown;
pub(super) mod span_tool;
pub(super) mod units;
