//! What a history step is called. The history only weighs a label: the bytes
//! it holds count toward the history's bound. Start's and the bar's steps are
//! named by plain text; the settings window names its own with words it
//! renders when drawn.

/// A step's name, as the history weighs it.
pub trait StepLabel {
    fn text_length(&self) -> usize;
}

impl StepLabel for String {
    fn text_length(&self) -> usize {
        self.len()
    }
}
