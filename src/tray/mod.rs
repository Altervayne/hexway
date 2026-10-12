//! The tray's wire format, pure std: what another process's
//! `Shell_NotifyIcon` and `Shell_NotifyIconGetRect` deliver to the window
//! that holds the tray role, decoded from the bytes of its `WM_COPYDATA`.
//! Every byte is untrusted: a size, a code, a string or a handle that is not
//! what the layout allows refuses the whole message, never panics and never
//! reads past what arrived. Strings are read to their first NUL or their
//! array's end and come out as `ShownText`. Whether the owner window belongs
//! to the process that sent the message is a question asked through a seam,
//! so the rules are tested without a second process.

// Submodules.
mod admission;
mod icon_message;
mod rect_request;
#[cfg(test)]
mod tests;
mod text;
mod wire;

pub(crate) use admission::{Refusal, RefusalTally, admit};
pub(crate) use icon_message::{IconMessage, TrayCommand, decode_icon_message};
pub(crate) use rect_request::{RectPart, decode_rect_request, rect_reply};
