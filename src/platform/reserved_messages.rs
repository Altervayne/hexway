//! The private messages the window procedure recognizes in the `WM_APP` range.
//! Every id lives in this one file so no two collide.

// -- Windows Imports --
use windows::Win32::UI::WindowsAndMessaging::WM_APP;

// ############################
// # Reserved custom messages #
// ############################
//
// `APPBAR_CALLBACK_MESSAGE` is the appbar's own notification channel;
// `WORKER_MESSAGE` is the seam a background worker posts to;
// `APPBAR_REASSERT_MESSAGE` is the re-assert a layout change posts to a bar;
// `DEFERRED_OPERATION_MESSAGE` runs the operations queued outside the handler;
// `WATCH_SIGNAL_MESSAGE` is a worker's signal noted as a pending event;
// `SHELL_CHANGE_MESSAGE` is the shell's report of a change to the app shortcuts;
// `TRAY_ORDER_MESSAGE` wakes the tray thread to read the orders left for it;
// `CLIPBOARD_ORDER_MESSAGE` wakes the clipboard thread to read its orders.

pub(super) const APPBAR_CALLBACK_MESSAGE: u32 = WM_APP + 0x0001;
pub(super) const WORKER_MESSAGE: u32 = WM_APP + 0x0002;
pub(super) const APPBAR_REASSERT_MESSAGE: u32 = WM_APP + 0x0003;
pub(super) const DEFERRED_OPERATION_MESSAGE: u32 = WM_APP + 0x0004;
pub(super) const WATCH_SIGNAL_MESSAGE: u32 = WM_APP + 0x0005;
pub(super) const SHELL_CHANGE_MESSAGE: u32 = WM_APP + 0x0006;
pub(super) const TRAY_ORDER_MESSAGE: u32 = WM_APP + 0x0007;
pub(super) const CLIPBOARD_ORDER_MESSAGE: u32 = WM_APP + 0x0008;

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::{
        APPBAR_CALLBACK_MESSAGE, APPBAR_REASSERT_MESSAGE, CLIPBOARD_ORDER_MESSAGE, DEFERRED_OPERATION_MESSAGE,
        SHELL_CHANGE_MESSAGE, TRAY_ORDER_MESSAGE, WATCH_SIGNAL_MESSAGE, WORKER_MESSAGE,
    };
    use windows::Win32::UI::WindowsAndMessaging::WM_APP;

    #[test]
    fn the_reserved_messages_are_distinct_and_private() {
        let reserved = [
            APPBAR_CALLBACK_MESSAGE,
            WORKER_MESSAGE,
            APPBAR_REASSERT_MESSAGE,
            DEFERRED_OPERATION_MESSAGE,
            WATCH_SIGNAL_MESSAGE,
            SHELL_CHANGE_MESSAGE,
            TRAY_ORDER_MESSAGE,
            CLIPBOARD_ORDER_MESSAGE,
        ];
        for (index, message) in reserved.iter().enumerate() {
            assert!(*message >= WM_APP && *message < 0xC000);
            assert!(!reserved[index + 1..].contains(message));
        }
    }
}
