//! What a live preview may show of another app's window, and the size its
//! card is laid out for. A window that asks not to be captured (a display
//! affinity) shows none. A minimized window's own frame is its minimized
//! caption, so its card is first sized from the frame it restores to: DWM
//! keeps an image of it from the moment it minimized, and a source DWM reports
//! no larger than that caption means it keeps none. Once registered, the
//! image's own size wins, since a snapped window restores to a frame its
//! placement does not record. Every read leaves the window's thread alone.

// -- Windows Imports --
use windows::Win32::UI::HiDpi::GetDpiForWindow;
use windows::Win32::UI::WindowsAndMessaging::{
    GetWindowDisplayAffinity, GetWindowPlacement, IsIconic, WDA_NONE, WINDOWPLACEMENT,
    WPF_RESTORETOMAXIMIZED,
};

// -- Crate Imports --
use super::foreign_window::ForeignWindow;
use super::frame_bounds::outer_rect;
use crate::platform::monitor::ScreenRectangle;
use crate::platform::window::WindowHandle;

/// A minimized window's caption at 100 percent, in physical pixels: the
/// least a source must exceed to be an image of the window.
const MINIMIZED_CAPTION: (i32, i32) = (160, 28);

/// The frame a preview shows a window at, in physical pixels.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PreviewFrame {
    pub width: i32,
    pub height: i32,
    /// Shown as DWM's image of it from when it minimized.
    pub minimized: bool,
}

impl ForeignWindow {
    /// Whether the window lets itself be captured. A display affinity, or a
    /// read that fails, means it does not.
    pub fn allows_capture(self) -> bool {
        let mut affinity = 0u32;
        // SAFETY: reads the window's display affinity, which any process may,
        // into the local.
        let read = unsafe { GetWindowDisplayAffinity(self.handle(), &mut affinity) };
        capture_allowed(read.ok().map(|()| affinity))
    }

    /// Whether the window is minimized now.
    pub(in crate::platform) fn is_minimized(self) -> bool {
        // SAFETY: a read of the window's state.
        unsafe { IsIconic(self.handle()) }.as_bool()
    }

    /// The frame its preview shows: its visible frame, or the frame it
    /// restores to while minimized. `None` when the window is gone, allows
    /// no capture, or cannot be read.
    pub fn preview_frame(self) -> Option<PreviewFrame> {
        if !self.is_alive() || !self.allows_capture() {
            return None;
        }
        let minimized = self.is_minimized();
        let (width, height) = if minimized {
            self.restored_size()?
        } else {
            let part = self.visible_part()?;
            (part.width(), part.height())
        };
        (width > 0 && height > 0).then_some(PreviewFrame {
            width,
            height,
            minimized,
        })
    }

    /// The size of the frame a minimized window restores to, read from the
    /// window manager's record of it.
    fn restored_size(self) -> Option<(i32, i32)> {
        let mut record = WINDOWPLACEMENT {
            length: size_of::<WINDOWPLACEMENT>() as u32,
            ..Default::default()
        };
        // SAFETY: reads the window manager's record of the window into the
        // local; nothing is sent to it.
        unsafe { GetWindowPlacement(self.handle(), &mut record) }.ok()?;
        let maximized = record.flags.0 & WPF_RESTORETOMAXIMIZED.0 != 0;
        // A minimized window counts as on the screen of the frame it restores to.
        let work_area = maximized
            .then(|| WindowHandle::from_raw(self.handle()).monitor_work_area())
            .flatten();
        let normal = record.rcNormalPosition;
        let restored = ScreenRectangle {
            left: normal.left,
            top: normal.top,
            right: normal.right,
            bottom: normal.bottom,
        };
        Some(restored_frame_size(restored, maximized, work_area))
    }

    /// Its minimized caption's size, when it can be read.
    pub(in crate::platform) fn caption_size(self) -> Option<(i32, i32)> {
        outer_rect(self.handle()).map(|rect| (rect.width(), rect.height()))
    }

    /// The window's DPI; 96 when it cannot be read.
    pub(in crate::platform) fn dpi(self) -> u32 {
        // SAFETY: a read of the window's DPI; any handle is accepted.
        match unsafe { GetDpiForWindow(self.handle()) } {
            0 => 96,
            dpi => dpi,
        }
    }
}

/// Whether a window with display affinity `affinity` (`None`: unreadable)
/// may be captured.
fn capture_allowed(affinity: Option<u32>) -> bool {
    affinity == Some(WDA_NONE.0)
}

/// The size a window restores to: its screen's work area when it restores
/// maximized and that area is known, else its restored frame.
fn restored_frame_size(
    restored: ScreenRectangle,
    maximized: bool,
    work_area: Option<ScreenRectangle>,
) -> (i32, i32) {
    let frame = work_area.filter(|_| maximized).unwrap_or(restored);
    (frame.width(), frame.height())
}

/// Whether a minimized source DWM reports at `source` is an image of the
/// window rather than its caption: `caption` large when it can be read, and
/// never under the caption at the window's `dpi`.
pub(in crate::platform) fn holds_image(
    source: (i32, i32),
    caption: Option<(i32, i32)>,
    dpi: u32,
) -> bool {
    let scaled = |pixels: i32| (pixels as f32 * dpi as f32 / 96.0).round() as i32;
    let least = (scaled(MINIMIZED_CAPTION.0), scaled(MINIMIZED_CAPTION.1));
    let (width, height) = caption.unwrap_or(least);
    let caption = (width.max(least.0), height.max(least.1));
    source.0 > caption.0 || source.1 > caption.1
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::{capture_allowed, holds_image, restored_frame_size};
    use crate::platform::ScreenRectangle;
    use windows::Win32::UI::WindowsAndMessaging::{WDA_EXCLUDEFROMCAPTURE, WDA_MONITOR, WDA_NONE};

    fn rect(left: i32, top: i32, right: i32, bottom: i32) -> ScreenRectangle {
        ScreenRectangle {
            left,
            top,
            right,
            bottom,
        }
    }

    #[test]
    fn only_a_window_with_no_display_affinity_is_captured() {
        assert!(capture_allowed(Some(WDA_NONE.0)));
        assert!(!capture_allowed(Some(WDA_MONITOR.0)));
        assert!(!capture_allowed(Some(WDA_EXCLUDEFROMCAPTURE.0)));
        assert!(!capture_allowed(None), "an unreadable window shows its icon");
    }

    #[test]
    fn a_minimized_window_is_sized_by_the_frame_it_restores_to() {
        let restored = rect(-8, 100, 1208, 900);
        let work_area = rect(0, 0, 2560, 1392);
        assert_eq!(restored_frame_size(restored, false, Some(work_area)), (1216, 800));
        assert_eq!(restored_frame_size(restored, true, Some(work_area)), (2560, 1392));
        assert_eq!(restored_frame_size(restored, true, None), (1216, 800), "no work area read");
    }

    #[test]
    fn a_source_no_larger_than_the_minimized_caption_is_no_image() {
        assert!(!holds_image((160, 28), None, 96));
        assert!(!holds_image((120, 20), None, 96));
        assert!(!holds_image((240, 42), Some((240, 42)), 144), "the caption at 150 percent");
        assert!(holds_image((1216, 800), Some((240, 42)), 144));
        assert!(holds_image((161, 28), None, 96));
        assert!(holds_image((160, 29), Some((100, 20)), 96), "never under the caption at 100 percent");
        assert!(!holds_image((150, 20), Some((100, 20)), 96));
        assert!(!holds_image((0, 0), Some((0, 0)), 96));
    }

    #[test]
    fn an_unread_caption_is_taken_at_the_window_s_scale() {
        assert!(holds_image((200, 35), None, 96));
        assert!(!holds_image((200, 35), None, 144), "the caption is 240 by 42 at 150 percent");
        assert!(!holds_image((320, 56), None, 192));
        assert!(holds_image((321, 56), Some((100, 20)), 192));
    }
}
