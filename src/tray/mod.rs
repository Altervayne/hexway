//! The tray, pure std: what another process's `Shell_NotifyIcon` and
//! `Shell_NotifyIconGetRect` deliver to the window that holds the tray role,
//! decoded from the bytes of its `WM_COPYDATA`, and every rule the tray
//! thread and the bar follow with it: the model of live icons and who owns
//! them, holding the role, passing every message on to Explorer, the appbar
//! copy Hexway's own bars send Explorer's tray while the role is held,
//! answering where an icon is, what a click on an icon sends its app, where
//! each icon shows and where a dragged one lands, how a dark glyph is
//! re-inked, and when Hexway shows an app's balloon itself. Beside the icons,
//! the badge book: the overlay icons and progress apps set on their windows
//! through the taskbar list, when the bar is handed it, and when the apps
//! are asked to send them again. Every byte from
//! another process is untrusted: a size, a code, a string or a handle that
//! is not what the layout allows refuses the whole message, never panics and
//! never reads past what arrived. Strings come out as `ShownText`. Which
//! process owns a window is asked through a seam, so the rules are tested
//! without a second process; the windows, the threads and the calls live in
//! `platform`.

// Submodules.
mod admission;
mod appbar_copy;
mod appbar_exchange;
mod badge_message;
mod badge_pacing;
mod badge_replay;
mod badges;
mod banners;
mod clicks;
mod drag;
mod forward;
mod icon_message;
mod identity;
mod inbox;
mod live_icon;
mod model;
mod pacing;
mod places;
mod promoted;
mod rect_answer;
mod rect_request;
mod reink;
mod role;
#[cfg(test)]
mod tests;
mod text;
mod wire;

pub(crate) use admission::{Refusal, RefusalTally};
pub(crate) use appbar_copy::{APPBAR_COPY_SIZE, APPBAR_DATA_SIZE, AppbarData, AppbarRoute, appbar_route};
pub(crate) use appbar_exchange::{ExchangeHands, exchange};
pub(crate) use badge_message::{
    BadgeMessage, OVERLAY_DESCRIPTION_MESSAGE, OVERLAY_MESSAGE, PROGRESS_STATE_MESSAGE, PROGRESS_VALUE_MESSAGE, ProgressState,
    THUMB_BAR_ADD_MESSAGE, decode_badge_message,
};
pub(crate) use badge_pacing::BadgePacer;
pub(crate) use badge_replay::{Replay, ReplayPlan};
pub(crate) use badges::{BadgeBook, BadgeRecord, Progress, REPLAY_GRACE};
pub(crate) use banners::{BalloonFate, BannerStack, balloon_fate, balloon_unread};
pub(crate) use clicks::{CallbackPost, TrayGesture, callback_posts};
pub(crate) use drag::{DragGround, DropAim, ScreenBox, aim, drop_move, lifts, marker_slot};
pub(crate) use forward::{DRAIN_WAIT, ForwardQueue, NOTICE_TIMEOUT, REQUEST_TIMEOUT, REQUEST_WAIT, Routing};
pub(crate) use identity::{LiveIconKey, ProcessStamp, TrayFacts, handle_bits, same_program};
pub(crate) use inbox::take_payload;
pub(crate) use live_icon::{LiveIcon, TrayPicture};
pub(crate) use model::{Change, TrayModel};
pub(crate) use pacing::{PaceStep, PublishPacer};
pub(crate) use places::{PlaceFacts, arrange, place_move};
pub(crate) use promoted::{PromotedEntry, windows_promotes};
pub(crate) use rect_answer::RectBook;
pub(crate) use reink::{relative_luminance, reinked, wants_reink};
pub(crate) use role::{FIRST_RECHECK, RoleAction, RoleHold, SECOND_RECHECK, TrayLook};
pub(crate) use text::SenderPath;
pub(crate) use wire::{PayloadKind, payload_kind};
#[cfg(test)]
pub(crate) use {
    admission::admit,
    appbar_copy::{appbar_copy, rect_read_back},
    appbar_exchange::Exchanged,
    badges::{BadgeChange, MOST_BADGES, MOST_BADGES_PER_PROCESS, Overlay},
    forward::{Pushed, routing},
    icon_message::{IconMessage, TrayCommand, decode_icon_message},
    rect_request::{RectPart, decode_rect_request, rect_reply},
    role::{REBROADCAST_SPACING, REORDER_SPACING, RETAKE_DELAY, STAND_ASIDE_LIMIT},
};
