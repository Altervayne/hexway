//! The host timers of the hover card and the tray's own surfaces: the
//! card's rest and stay, then its window hiding once its fade has run; a
//! tray icon's blink, the rest over the chevron while a tray icon is
//! dragged, Hexway's own balloon banners running out, and the hidden icons'
//! face waiting on an app's menu; the wait for the account's name, and for
//! the icon pack's answers; and the pointer's rest on a menu row before its
//! submenu opens or closes, and on a preview's card before its window peeks;
//! and the waits before bars that could not be put right, and lost glass, are
//! tried again, and the input language read again.
//! They route through one tick of the app-wide table.

// -- Std Imports --
use std::time::Duration;

// -- Crate Imports --
use crate::platform::TimerId;

/// The one-shot end of the hover card's rest, then of its stay.
pub(in crate::app::state) const HOVER_CARD_TIMER: TimerId = TimerId(35);
/// The end of a tray icon's blink: a slot its app hid closes after it.
pub(in crate::app::state) const TRAY_BLINK_TIMER: TimerId = TimerId(36);
/// The one-shot end of the hover card's fade: its window hides.
pub(in crate::app::state) const CARD_FADED_TIMER: TimerId = TimerId(37);
/// The one-shot end of a dragged tray icon's rest over the chevron.
pub(in crate::app::state) const TRAY_DRAG_REST_TIMER: TimerId = TimerId(38);
pub(in crate::app::state) const TRAY_DRAG_REST: Duration = Duration::from_millis(500);
/// The one-shot end of the oldest balloon banner's time.
pub(in crate::app::state) const BALLOON_TIMER: TimerId = TimerId(39);
/// The one-shot end of the wait for the account's name: the user name shows
/// until the name arrives.
pub(in crate::app::state) const ACCOUNT_NAME_TIMER: TimerId = TimerId(45);
pub(in crate::app::state) const ACCOUNT_NAME_WAIT: Duration = Duration::from_secs(2);
/// The one-shot look at the hidden icons' face held open for an app's menu.
pub(in crate::app::state) const TRAY_MENU_TIMER: TimerId = TimerId(47);
/// The one-shot end of the pointer's rest on a menu row, after which a
/// submenu opens or closes.
pub(in crate::app::state) const SUBMENU_HOVER_TIMER: TimerId = TimerId(48);
/// The end of the oldest icon lookup's wait for the icon pack, after which
/// its job goes to the shell lanes.
pub(in crate::app::state) const ICON_PACK_TIMER: TimerId = TimerId(63);
/// The one-shot end of the pointer's rest on a preview's card, after which
/// its window peeks.
pub(in crate::app::state) const PEEK_TIMER: TimerId = TimerId(67);
/// The one-shot wait before the next try at bars that could not be put right.
pub(in crate::app::state) const BAR_RETRY_TIMER: TimerId = TimerId(72);
/// The one-shot wait before the next try at lost glass, or before glass no
/// longer wanted lets its compositor go.
pub(in crate::app::state) const GLASS_TIMER: TimerId = TimerId(76);
/// The one-shot wait before the update's card counts on, or goes.
pub(in crate::app::state) const UPDATE_TIMER: TimerId = TimerId(90);
/// The one-shot wait before the input language is read again.
pub(in crate::app::state) const LANGUAGE_TIMER: TimerId = TimerId(91);

/// The work one of these timers asks for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(in crate::app::state) enum SurfaceTick {
    /// The hover card's rest or stay ended.
    HoverCard,
    /// A tray icon its app hid has been gone long enough to close its slot.
    TrayBlink,
    CardFaded,
    TrayDragRest,
    Balloon,
    /// The account's name did not come in time.
    AccountName,
    /// The wait for an app's menu over the hidden icons' face, or its
    /// ceiling, ran out.
    TrayMenu,
    /// The pointer rested on a menu row for the menu delay.
    SubmenuHover,
    /// An icon lookup waited for the icon pack as long as it may.
    IconPack,
    /// The pointer rested on a preview's card long enough to peek its window.
    Peek,
    /// Bars that could not be put right are due another try.
    BarRetry,
    /// Glass is due another try, or its end.
    Glass,
    /// The update's card has a second to count, or was up long enough.
    Update,
    /// The input language is due another read.
    Language,
}

/// The work `timer` asks for, when it is one of these.
pub(in crate::app::state) fn surface_tick(timer: TimerId) -> Option<SurfaceTick> {
    match timer {
        HOVER_CARD_TIMER => Some(SurfaceTick::HoverCard),
        TRAY_BLINK_TIMER => Some(SurfaceTick::TrayBlink),
        CARD_FADED_TIMER => Some(SurfaceTick::CardFaded),
        TRAY_DRAG_REST_TIMER => Some(SurfaceTick::TrayDragRest),
        BALLOON_TIMER => Some(SurfaceTick::Balloon),
        ACCOUNT_NAME_TIMER => Some(SurfaceTick::AccountName),
        TRAY_MENU_TIMER => Some(SurfaceTick::TrayMenu),
        SUBMENU_HOVER_TIMER => Some(SurfaceTick::SubmenuHover),
        ICON_PACK_TIMER => Some(SurfaceTick::IconPack),
        PEEK_TIMER => Some(SurfaceTick::Peek),
        BAR_RETRY_TIMER => Some(SurfaceTick::BarRetry),
        GLASS_TIMER => Some(SurfaceTick::Glass),
        UPDATE_TIMER => Some(SurfaceTick::Update),
        LANGUAGE_TIMER => Some(SurfaceTick::Language),
        _ => None,
    }
}
