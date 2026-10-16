//! What shell32's taskbar list sends the window named by the topmost tray's
//! `TaskbandHWND` property: each call an app makes on `ITaskbarList3` arrives
//! as a sent `WM_USER + n` message with the app's window in `wParam`. Here
//! the overlay icon and the two progress calls are decoded; the overlay's
//! description and the thumbnail toolbar carry a shared section, read by the
//! tray inside the call (`section`, `thumb_bar`), and every other number
//! decodes to nothing. Progress arrives already scaled by shell32 to
//! 0..=65535.

// -- Crate Imports --
use super::admission::Refusal;
use super::identity::handle_bits;

const WM_USER: u32 = 0x0400;
/// `SetProgressValue`: `lParam` is the progress, 0..=65535.
pub(crate) const PROGRESS_VALUE_MESSAGE: u32 = WM_USER + 64;
/// `SetProgressState`: `lParam` is a `TBPF_` flag.
pub(crate) const PROGRESS_STATE_MESSAGE: u32 = WM_USER + 65;
/// `ThumbBarAddButtons` and `ThumbBarUpdateButtons`: `lParam` is a
/// section holding the buttons.
pub(crate) const THUMB_BAR_ADD_MESSAGE: u32 = WM_USER + 76;
pub(crate) const THUMB_BAR_UPDATE_MESSAGE: u32 = WM_USER + 77;
/// `ThumbBarSetImageList`: `lParam` is a section holding the image list.
pub(crate) const THUMB_BAR_IMAGES_MESSAGE: u32 = WM_USER + 78;
/// `SetOverlayIcon`'s icon: `lParam` is the `HICON`, zero to clear.
pub(crate) const OVERLAY_MESSAGE: u32 = WM_USER + 79;
/// `SetOverlayIcon`'s description: `lParam` is a shell32 section handle,
/// valid only during the call, or zero for none.
pub(crate) const OVERLAY_DESCRIPTION_MESSAGE: u32 = WM_USER + 85;

/// A progress that shows: the `TBPF_` flags other than none.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub(crate) enum ProgressState {
    /// `TBPF_INDETERMINATE`: busy, with no known length.
    Indeterminate,
    /// `TBPF_NORMAL`.
    Normal,
    /// `TBPF_ERROR`.
    Error,
    /// `TBPF_PAUSED`.
    Paused,
}

/// One decoded taskbar list call; `window` is the app's window bits,
/// sign-extended as every handle is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum BadgeMessage {
    /// The overlay icon's handle value as sent; zero clears it.
    Overlay { window: isize, icon: u32 },
    /// A progress state; `None` removes the progress.
    ProgressState { window: isize, state: Option<ProgressState> },
    ProgressValue { window: isize, value: u16 },
}

impl BadgeMessage {
    pub(crate) fn window(self) -> isize {
        match self {
            BadgeMessage::Overlay { window, .. }
            | BadgeMessage::ProgressState { window, .. }
            | BadgeMessage::ProgressValue { window, .. } => window,
        }
    }
}

/// The call `message` carries with `wparam` and `lparam`; `None` for a
/// message that is not one of the three, a refusal for one whose value is
/// outside what the call allows.
pub(crate) fn decode_badge_message(message: u32, wparam: usize, lparam: isize) -> Option<Result<BadgeMessage, Refusal>> {
    let window = handle_bits(wparam as u32);
    let decoded = match message {
        OVERLAY_MESSAGE => Ok(BadgeMessage::Overlay { window, icon: lparam as u32 }),
        PROGRESS_STATE_MESSAGE => progress_state(lparam).map(|state| BadgeMessage::ProgressState { window, state }),
        PROGRESS_VALUE_MESSAGE => u16::try_from(lparam)
            .map(|value| BadgeMessage::ProgressValue { window, value })
            .map_err(|_| Refusal::Progress),
        _ => return None,
    };
    Some(decoded)
}

fn progress_state(flag: isize) -> Result<Option<ProgressState>, Refusal> {
    match flag {
        0 => Ok(None),
        1 => Ok(Some(ProgressState::Indeterminate)),
        2 => Ok(Some(ProgressState::Normal)),
        4 => Ok(Some(ProgressState::Error)),
        8 => Ok(Some(ProgressState::Paused)),
        _ => Err(Refusal::Progress),
    }
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::{
        BadgeMessage, OVERLAY_DESCRIPTION_MESSAGE, OVERLAY_MESSAGE, PROGRESS_STATE_MESSAGE, PROGRESS_VALUE_MESSAGE,
        ProgressState, THUMB_BAR_ADD_MESSAGE, decode_badge_message,
    };
    use crate::tray::admission::Refusal;

    const WINDOW: usize = 0xB0398;

    #[test]
    fn the_message_numbers_are_the_ones_shell32_sends() {
        assert_eq!(
            (PROGRESS_VALUE_MESSAGE, PROGRESS_STATE_MESSAGE, THUMB_BAR_ADD_MESSAGE, OVERLAY_MESSAGE, OVERLAY_DESCRIPTION_MESSAGE),
            (0x0440, 0x0441, 0x044C, 0x044F, 0x0455)
        );
    }

    #[test]
    fn an_overlay_carries_its_icon_and_zero_clears() {
        assert_eq!(
            decode_badge_message(OVERLAY_MESSAGE, WINDOW, 0x50479),
            Some(Ok(BadgeMessage::Overlay { window: 0xB0398, icon: 0x50479 }))
        );
        assert_eq!(decode_badge_message(OVERLAY_MESSAGE, WINDOW, 0), Some(Ok(BadgeMessage::Overlay { window: 0xB0398, icon: 0 })));
    }

    #[test]
    fn every_known_progress_state_decodes_and_any_other_is_refused() {
        let state = |flag: isize| decode_badge_message(PROGRESS_STATE_MESSAGE, WINDOW, flag);
        let shown = |expected: Option<ProgressState>| Some(Ok(BadgeMessage::ProgressState { window: 0xB0398, state: expected }));
        assert_eq!(state(0), shown(None));
        assert_eq!(state(1), shown(Some(ProgressState::Indeterminate)));
        assert_eq!(state(2), shown(Some(ProgressState::Normal)));
        assert_eq!(state(4), shown(Some(ProgressState::Error)));
        assert_eq!(state(8), shown(Some(ProgressState::Paused)));
        for refused in [3, 6, 16, -1, -8, isize::MIN] {
            assert_eq!(state(refused), Some(Err(Refusal::Progress)), "{refused}");
        }
    }

    #[test]
    fn a_progress_value_is_taken_up_to_65535_and_refused_past_it_or_below_zero() {
        let value = |lparam: isize| decode_badge_message(PROGRESS_VALUE_MESSAGE, WINDOW, lparam);
        assert_eq!(value(0x4CCC), Some(Ok(BadgeMessage::ProgressValue { window: 0xB0398, value: 19660 })));
        assert_eq!(value(0), Some(Ok(BadgeMessage::ProgressValue { window: 0xB0398, value: 0 })));
        assert_eq!(value(65535), Some(Ok(BadgeMessage::ProgressValue { window: 0xB0398, value: 65535 })));
        for refused in [65536, -1, isize::MAX] {
            assert_eq!(value(refused), Some(Err(Refusal::Progress)), "{refused}");
        }
    }

    #[test]
    fn the_description_the_thumbnail_toolbar_and_other_numbers_decode_to_nothing() {
        for message in [OVERLAY_DESCRIPTION_MESSAGE, THUMB_BAR_ADD_MESSAGE, 0x044B, 0x04EF, 0x004A, 0] {
            assert_eq!(decode_badge_message(message, WINDOW, 0xC09D), None, "{message:#X}");
        }
    }

    #[test]
    fn a_32_bit_app_s_zero_extended_window_matches_its_sign_extended_bits() {
        let zero_extended = 0xFFFF_FFF0usize;
        let sign_extended = -16isize as usize;
        let window = |wparam: usize| decode_badge_message(OVERLAY_MESSAGE, wparam, 0).and_then(Result::ok).map(BadgeMessage::window);
        assert_eq!(window(zero_extended), Some(-16));
        assert_eq!(window(zero_extended), window(sign_extended));
    }
}
