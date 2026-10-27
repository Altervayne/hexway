//! What an icon's app hears when the person uses its icon on the bar: the
//! mouse messages a click is made of, then the "select" or the context-menu
//! message apps of version 3 and 4 expect, posted to the owner window under
//! the icon's own callback message. A version 4 icon is told the anchor
//! point in `wParam` (x then y, each 16 bits) and the event and its id in
//! `lParam`; older icons are told their id in `wParam` and the event in
//! `lParam`. A click is delivered on release, so a drag or a slip off the
//! icon runs nothing; the caller decides that. Only a click lets the app take
//! the foreground, so its menu holds the keyboard; a hover never does. When
//! Hexway shows an app's balloon itself, the app hears it shown, clicked or
//! timed out, as Explorer would tell it. A second left click on the same
//! icon, soon enough and near enough, is a double click, wherever the icon
//! shows: the bar and the hidden icons' face keep one history.

// -- Std Imports --
use std::time::{Duration, Instant};

/// The window messages a gesture is spelled in.
const WM_CONTEXTMENU: u32 = 0x007B;
const WM_MOUSEMOVE: u32 = 0x0200;
const WM_LBUTTONDOWN: u32 = 0x0201;
const WM_LBUTTONUP: u32 = 0x0202;
const WM_LBUTTONDBLCLK: u32 = 0x0203;
const WM_RBUTTONDOWN: u32 = 0x0204;
const WM_RBUTTONUP: u32 = 0x0205;
const WM_MBUTTONDOWN: u32 = 0x0207;
const WM_MBUTTONUP: u32 = 0x0208;
/// The tray's own notifications, from `WM_USER`.
const NIN_SELECT: u32 = 0x0400;
const NIN_KEYSELECT: u32 = 0x0401;
const NIN_BALLOONSHOW: u32 = 0x0402;
const NIN_BALLOONTIMEOUT: u32 = 0x0404;
const NIN_BALLOONUSERCLICK: u32 = 0x0405;
const NIN_POPUPOPEN: u32 = 0x0406;
const NIN_POPUPCLOSE: u32 = 0x0407;

/// What the person did to an icon.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum TrayGesture {
    /// A left press and release on the icon.
    Click,
    /// A second left click within the double-click time and distance.
    DoubleClick,
    /// A right press and release: the app's menu.
    ContextClick,
    MiddleClick,
    /// The pointer moved over the icon.
    Hover,
    /// Enter or Space on the icon in the tray panel.
    KeySelect,
    /// Shift+F10 or the Menu key on the icon in the tray panel.
    KeyMenu,
    /// A version 4 icon that draws its own popup: the pointer rested on it,
    /// then left.
    PopupOpen,
    PopupClose,
    /// Hexway showed the icon's balloon on its own banner; the person
    /// clicked the banner; the banner ran out or was closed.
    BalloonShown,
    BalloonClicked,
    BalloonTimedOut,
}

impl TrayGesture {
    /// Whether the app may take the foreground for it: every click and key,
    /// never a hover, a popup or a balloon coming and going.
    pub(crate) fn grants_foreground(self) -> bool {
        !matches!(
            self,
            TrayGesture::Hover
                | TrayGesture::PopupOpen
                | TrayGesture::PopupClose
                | TrayGesture::BalloonShown
                | TrayGesture::BalloonTimedOut
        )
    }
}

/// The last left click on an icon, on the bar or in the hidden icons' face:
/// which icon, the screen point, and when.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct LastClick {
    pub(crate) id: u64,
    pub(crate) at: (i32, i32),
    pub(crate) when: Instant,
}

/// What a left click on the icon `id` at the screen point `at` is at `now`,
/// after `last`: a double click when it is the same icon's second within the
/// double-click `time` and within half the double-click `rect` across and
/// down of the first, else a click; and the click to keep. A double click
/// keeps none, so a third click is a click again.
pub(crate) fn click_gesture(
    last: Option<LastClick>,
    (id, at): (u64, (i32, i32)),
    now: Instant,
    (time, rect): (Duration, (i32, i32)),
) -> (TrayGesture, Option<LastClick>) {
    let double = last.is_some_and(|last| {
        last.id == id
            && now.saturating_duration_since(last.when) <= time
            && (at.0 - last.at.0).abs() <= rect.0 / 2
            && (at.1 - last.at.1).abs() <= rect.1 / 2
    });
    match double {
        true => (TrayGesture::DoubleClick, None),
        false => (TrayGesture::Click, Some(LastClick { id, at, when: now })),
    }
}

/// One message posted to the owner window, under the icon's callback.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct CallbackPost {
    pub(crate) wparam: usize,
    pub(crate) lparam: isize,
}

/// The messages `gesture` on the icon `uid` of `version` posts, in order,
/// with `anchor` the screen point a version 4 app places its menu at.
pub(crate) fn callback_posts(version: u32, uid: u32, gesture: TrayGesture, anchor: (i32, i32)) -> Vec<CallbackPost> {
    let modern = version >= 3;
    let events: &[u32] = match gesture {
        TrayGesture::Click if modern => &[WM_LBUTTONDOWN, WM_LBUTTONUP, NIN_SELECT],
        TrayGesture::Click => &[WM_LBUTTONDOWN, WM_LBUTTONUP],
        TrayGesture::DoubleClick => &[WM_LBUTTONDBLCLK, WM_LBUTTONUP],
        TrayGesture::ContextClick if modern => &[WM_RBUTTONDOWN, WM_RBUTTONUP, WM_CONTEXTMENU],
        TrayGesture::ContextClick => &[WM_RBUTTONDOWN, WM_RBUTTONUP],
        TrayGesture::MiddleClick => &[WM_MBUTTONDOWN, WM_MBUTTONUP],
        TrayGesture::Hover => &[WM_MOUSEMOVE],
        TrayGesture::KeySelect if modern => &[NIN_KEYSELECT],
        TrayGesture::KeySelect => &[WM_LBUTTONDOWN, WM_LBUTTONUP],
        TrayGesture::KeyMenu if modern => &[WM_CONTEXTMENU],
        TrayGesture::KeyMenu => &[WM_RBUTTONDOWN, WM_RBUTTONUP],
        TrayGesture::PopupOpen if version == 4 => &[NIN_POPUPOPEN],
        TrayGesture::PopupClose if version == 4 => &[NIN_POPUPCLOSE],
        TrayGesture::PopupOpen | TrayGesture::PopupClose => &[],
        TrayGesture::BalloonShown => &[NIN_BALLOONSHOW],
        TrayGesture::BalloonClicked => &[NIN_BALLOONUSERCLICK],
        TrayGesture::BalloonTimedOut => &[NIN_BALLOONTIMEOUT],
    };
    events.iter().map(|event| encode(version, uid, *event, anchor)).collect()
}

/// One event in the encoding of `version`.
fn encode(version: u32, uid: u32, event: u32, (x, y): (i32, i32)) -> CallbackPost {
    if version == 4 {
        let low = |value: i32| (value as u16) as usize;
        CallbackPost {
            wparam: low(x) | (low(y) << 16),
            lparam: ((event & 0xFFFF) | ((uid & 0xFFFF) << 16)) as isize,
        }
    } else {
        CallbackPost { wparam: uid as usize, lparam: event as isize }
    }
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::{CallbackPost, LastClick, TrayGesture, callback_posts, click_gesture};
    use std::time::{Duration, Instant};

    /// Windows' default double-click time and rectangle.
    const WINDOWS: (Duration, (i32, i32)) = (Duration::from_millis(500), (4, 4));

    #[test]
    fn a_second_click_soon_and_near_on_the_same_icon_is_a_double_and_a_third_a_single() {
        let start = Instant::now();
        let later = |milliseconds| start + Duration::from_millis(milliseconds);
        let (single, kept) = click_gesture(None, (7, (100, 200)), start, WINDOWS);
        assert_eq!((single, kept), (TrayGesture::Click, Some(LastClick { id: 7, at: (100, 200), when: start })));
        let (double, cleared) = click_gesture(kept, (7, (102, 198)), later(300), WINDOWS);
        assert_eq!((double, cleared), (TrayGesture::DoubleClick, None));
        let (third, _) = click_gesture(cleared, (7, (102, 198)), later(400), WINDOWS);
        assert_eq!(third, TrayGesture::Click, "a third click is a single");
        let (slow, _) = click_gesture(kept, (7, (100, 200)), later(501), WINDOWS);
        assert_eq!(slow, TrayGesture::Click, "too slow");
        let (far, _) = click_gesture(kept, (7, (103, 200)), later(100), WINDOWS);
        assert_eq!(far, TrayGesture::Click, "too far across");
        let (low, _) = click_gesture(kept, (7, (100, 197)), later(100), WINDOWS);
        assert_eq!(low, TrayGesture::Click, "too far down");
        let (other, kept_other) = click_gesture(kept, (8, (100, 200)), later(100), WINDOWS);
        assert_eq!((other, kept_other.map(|last| last.id)), (TrayGesture::Click, Some(8)), "another icon starts anew");
    }

    /// The event and the id a version 4 `lParam` carries, and the anchor its
    /// `wParam` carries, read back as an app reads them.
    fn read_modern(post: CallbackPost) -> (u32, u32, i16, i16) {
        let lparam = post.lparam as u32;
        (lparam & 0xFFFF, lparam >> 16, post.wparam as u16 as i16, (post.wparam >> 16) as u16 as i16)
    }

    #[test]
    fn a_version_four_click_is_down_up_then_select_with_the_anchor() {
        let posts = callback_posts(4, 5, TrayGesture::Click, (1210, 790));
        let read: Vec<(u32, u32, i16, i16)> = posts.into_iter().map(read_modern).collect();
        assert_eq!(read, [(0x201, 5, 1210, 790), (0x202, 5, 1210, 790), (0x400, 5, 1210, 790)]);
    }

    #[test]
    fn a_version_four_anchor_left_of_the_main_screen_reads_back_negative() {
        let post = callback_posts(4, 3, TrayGesture::ContextClick, (-1500, -20))[2];
        assert_eq!(read_modern(post), (0x7B, 3, -1500, -20));
    }

    #[test]
    fn a_legacy_icon_hears_its_id_and_the_event_and_no_select() {
        let posts = callback_posts(0, 9, TrayGesture::Click, (1, 2));
        assert_eq!(posts, [CallbackPost { wparam: 9, lparam: 0x201 }, CallbackPost { wparam: 9, lparam: 0x202 }]);
        let right = callback_posts(0, 9, TrayGesture::ContextClick, (1, 2));
        assert_eq!(right.iter().map(|post| post.lparam).collect::<Vec<_>>(), [0x204, 0x205]);
    }

    #[test]
    fn a_version_three_icon_gets_select_and_the_menu_message_in_the_old_encoding() {
        let left = callback_posts(3, 2, TrayGesture::Click, (1, 2));
        assert_eq!(left.last(), Some(&CallbackPost { wparam: 2, lparam: 0x400 }));
        let right = callback_posts(3, 2, TrayGesture::ContextClick, (1, 2));
        assert_eq!(right.iter().map(|post| post.lparam).collect::<Vec<_>>(), [0x204, 0x205, 0x7B]);
        assert_eq!(callback_posts(3, 2, TrayGesture::KeySelect, (0, 0)), [CallbackPost { wparam: 2, lparam: 0x401 }]);
    }

    #[test]
    fn the_keyboard_spells_a_click_for_an_icon_that_knows_no_select() {
        let select = callback_posts(0, 1, TrayGesture::KeySelect, (0, 0));
        assert_eq!(select.iter().map(|post| post.lparam).collect::<Vec<_>>(), [0x201, 0x202]);
        let menu = callback_posts(4, 1, TrayGesture::KeyMenu, (40, 50));
        assert_eq!(menu.into_iter().map(read_modern).collect::<Vec<_>>(), [(0x7B, 1, 40, 50)]);
    }

    #[test]
    fn double_middle_and_hover_spell_their_own_events() {
        let lparams = |gesture| callback_posts(0, 1, gesture, (0, 0)).iter().map(|post| post.lparam).collect::<Vec<_>>();
        assert_eq!(lparams(TrayGesture::DoubleClick), [0x203, 0x202]);
        assert_eq!(lparams(TrayGesture::MiddleClick), [0x207, 0x208]);
        assert_eq!(lparams(TrayGesture::Hover), [0x200]);
    }

    #[test]
    fn only_a_version_four_icon_hears_its_popup_and_only_clicks_grant_the_foreground() {
        assert_eq!(callback_posts(4, 1, TrayGesture::PopupOpen, (0, 0)).len(), 1);
        assert_eq!(read_modern(callback_posts(4, 1, TrayGesture::PopupClose, (0, 0))[0]).0, 0x407);
        assert!(callback_posts(3, 1, TrayGesture::PopupOpen, (0, 0)).is_empty());
        for gesture in [TrayGesture::Click, TrayGesture::ContextClick, TrayGesture::KeySelect, TrayGesture::KeyMenu] {
            assert!(gesture.grants_foreground(), "{gesture:?}");
        }
        for gesture in [TrayGesture::Hover, TrayGesture::PopupOpen, TrayGesture::PopupClose] {
            assert!(!gesture.grants_foreground(), "{gesture:?}");
        }
    }

    #[test]
    fn a_banner_s_app_hears_it_shown_clicked_and_timed_out_and_only_the_click_grants_the_foreground() {
        let modern = |gesture| read_modern(callback_posts(4, 6, gesture, (0, 0))[0]);
        assert_eq!(modern(TrayGesture::BalloonShown).0, 0x402);
        assert_eq!(modern(TrayGesture::BalloonClicked), (0x405, 6, 0, 0));
        assert_eq!(modern(TrayGesture::BalloonTimedOut).0, 0x404);
        let legacy = callback_posts(0, 6, TrayGesture::BalloonClicked, (0, 0));
        assert_eq!(legacy, [CallbackPost { wparam: 6, lparam: 0x405 }], "every version hears its balloon");
        assert!(TrayGesture::BalloonClicked.grants_foreground());
        assert!(!TrayGesture::BalloonShown.grants_foreground() && !TrayGesture::BalloonTimedOut.grants_foreground());
    }

    #[test]
    fn an_id_too_wide_for_sixteen_bits_keeps_its_low_half_in_version_four() {
        let post = callback_posts(4, 0x0001_0007, TrayGesture::Hover, (0, 0))[0];
        assert_eq!(read_modern(post).1, 7);
        assert_eq!(callback_posts(0, 0x0001_0007, TrayGesture::Hover, (0, 0))[0].wparam, 0x0001_0007);
    }
}
