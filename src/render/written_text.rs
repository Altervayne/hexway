//! Which texts a frame writes, where and in which colour, and the same frame
//! without them: for the tests that measure what a text stands on.

// -- Std Imports --
use std::cell::{Cell, RefCell};

// -- Crate Imports --
use super::color::Color;
use super::geometry::{LogicalRect, LogicalSize};
use super::text_style::TextAlignment;

thread_local! {
    static WRITTEN: RefCell<Vec<WrittenText>> = const { RefCell::new(Vec::new()) };
    static MUTED: Cell<bool> = const { Cell::new(false) };
}

/// One text a frame wrote.
#[derive(Clone, Debug, PartialEq)]
pub struct WrittenText {
    pub text: String,
    /// The line's own box, as wide as it is written.
    pub bounds: LogicalRect,
    pub color: Color,
}

/// What `draw` returns, and every text it wrote on this thread.
pub fn texts_of<T>(draw: impl FnOnce() -> T) -> (T, Vec<WrittenText>) {
    WRITTEN.take();
    let drawn = draw();
    (drawn, WRITTEN.take())
}

/// What `draw` returns with no text written.
pub fn without_text<T>(draw: impl FnOnce() -> T) -> T {
    MUTED.set(true);
    let drawn = draw();
    MUTED.set(false);
    WRITTEN.take();
    drawn
}

/// Note `text`, `size` large, and say whether it is left out.
pub(super) fn note(text: &str, size: LogicalSize, bounds: LogicalRect, color: Color, alignment: TextAlignment) -> bool {
    let (width, middle) = (size.width.min(bounds.width()), (bounds.top + bounds.bottom) / 2.0);
    let left = match alignment {
        TextAlignment::Leading => bounds.left,
        TextAlignment::Center => (bounds.left + bounds.right - width) / 2.0,
        TextAlignment::Trailing => bounds.right - width,
    };
    let bounds = LogicalRect { left, right: left + width, top: middle - size.height / 2.0, bottom: middle + size.height / 2.0 };
    WRITTEN.with_borrow_mut(|written| written.push(WrittenText { text: text.to_owned(), bounds, color }));
    MUTED.get()
}
