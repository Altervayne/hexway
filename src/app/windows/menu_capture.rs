//! The windows an app's menu showed when it opened. Its close rows act on
//! these alone, and only on those still alive, so a window that opened since
//! is never closed from it; a menu whose app's windows are no longer the ones
//! it showed is stale.

// -- Crate Imports --
use crate::platform::ForeignWindow;

/// The windows a menu showed, in its app's order.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(in crate::app) struct MenuCapture {
    windows: Vec<ForeignWindow>,
}

impl MenuCapture {
    pub(in crate::app) fn new(windows: Vec<ForeignWindow>) -> MenuCapture {
        MenuCapture { windows }
    }

    /// Whether the app's windows `now` are still the ones the menu showed.
    pub(in crate::app) fn still_shows(&self, now: &[ForeignWindow]) -> bool {
        self.windows == now
    }

    /// The windows a close row closes: those it showed that `is_alive` still
    /// finds.
    pub(in crate::app) fn to_close(
        &self,
        is_alive: impl Fn(ForeignWindow) -> bool,
    ) -> Vec<ForeignWindow> {
        self.windows
            .iter()
            .copied()
            .filter(|window| is_alive(*window))
            .collect()
    }
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::MenuCapture;
    use crate::platform::ForeignWindow;

    fn window(bits: isize) -> ForeignWindow {
        ForeignWindow::for_test(bits, 10)
    }

    #[test]
    fn closing_one_window_never_closes_one_that_opened_after_the_menu() {
        let capture = MenuCapture::new(vec![window(1)]);
        let now = [window(1), window(2)];
        assert!(!capture.still_shows(&now), "the menu is stale");
        assert_eq!(capture.to_close(|_| true), [window(1)]);
    }

    #[test]
    fn close_all_closes_only_what_it_showed_that_is_still_alive() {
        let capture = MenuCapture::new(vec![window(1), window(2), window(3)]);
        assert!(capture.still_shows(&[window(1), window(2), window(3)]));
        let closed = capture.to_close(|window| window.bits() != 2);
        assert_eq!(closed, [window(1), window(3)]);
        let recycled = ForeignWindow::for_test(3, 99);
        assert!(!capture.still_shows(&[window(1), window(2), recycled]));
        assert!(MenuCapture::default().to_close(|_| true).is_empty());
    }
}
