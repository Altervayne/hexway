//! The formats a program adds to a copy to keep it out of a history. Two
//! say so by being there; the third holds a number, zero for no. One that is
//! there and cannot be read says no.

// -- Crate Imports --
use super::source::{ClipboardSource, Marker};

/// Whether a marker that needs no reading keeps the copy out. The clipboard
/// is not opened.
pub(super) fn kept_out(clipboard: &dyn ClipboardSource) -> bool {
    clipboard.carries(Marker::MonitorsExcluded) || clipboard.carries(Marker::ViewersIgnored)
}

/// Whether any marker keeps out the copy on the clipboard this thread has
/// open.
pub(super) fn kept_out_when_open(clipboard: &dyn ClipboardSource) -> bool {
    kept_out(clipboard)
        || clipboard.carries(Marker::HistoryAllowed)
            && clipboard.marker_value(Marker::HistoryAllowed).is_none_or(|allowed| allowed == 0)
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::{kept_out, kept_out_when_open};
    use crate::platform::clipboard_watch::fake_clipboard::FakeClipboard;
    use crate::platform::clipboard_watch::source::Marker;

    #[test]
    fn each_marker_keeps_the_copy_out_and_an_unreadable_one_too() {
        assert!(!kept_out(&FakeClipboard::with_text("a")) && !kept_out_when_open(&FakeClipboard::with_text("a")));
        for marker in [Marker::MonitorsExcluded, Marker::ViewersIgnored] {
            for value in [None, Some(0), Some(1)] {
                let marked = FakeClipboard::with_text("a").marked(marker, value);
                assert!(kept_out(&marked) && kept_out_when_open(&marked), "{marker:?} {value:?}");
            }
        }
        for (value, out) in [(None, true), (Some(0), true), (Some(1), false), (Some(7), false)] {
            let marked = FakeClipboard::with_text("a").marked(Marker::HistoryAllowed, value);
            assert!(!kept_out(&marked), "it is only known once open");
            assert_eq!(kept_out_when_open(&marked), out, "{value:?}");
        }
    }
}
