//! The tray, pure std: what another process's `Shell_NotifyIcon` and
//! `Shell_NotifyIconGetRect` deliver to the window that holds the tray role,
//! decoded from the bytes of its `WM_COPYDATA`, and every rule the tray
//! thread and the bar follow with it: the model of live icons and who owns
//! them, holding the role, passing every message on to Explorer, the appbar
//! copy Hexway's own bars send Explorer's tray while the role is held,
//! answering which window hides on an edge, answering where an icon is, what a click on an icon sends its app, where
//! each icon shows (Windows' own icons Hexway shows its own of are off by
//! default) and where a dragged one lands, how a dark glyph is
//! re-inked, when Hexway shows an app's balloon itself, and how long the
//! hidden icons' face stays open for an app's menu, and the probe icon a take
//! sends to check those layouts still hold. Beside the icons,
//! the badge book: the overlay icons, their descriptions and progress apps
//! set on their windows through the taskbar list, when the bar is handed it,
//! and when the apps are asked to send them again; the thumbnail toolbars
//! apps add under their previews; and the windows apps ask to leave off the
//! taskbar or to treat as fullscreen. Every byte from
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
mod appbar_query;
mod badge_message;
mod badge_pacing;
mod badge_replay;
mod badge_rounds;
mod badges;
mod banners;
mod clicks;
mod drag;
mod face_menu;
mod forward;
mod menu_popup;
mod icon_message;
mod identity;
mod inbox;
mod live_icon;
mod model;
mod pacing;
mod places;
mod probe_detail;
mod promoted;
mod rect_answer;
mod rect_request;
mod reink;
mod role;
mod section;
mod self_probe;
mod system_icons;
#[cfg(test)]
mod tests;
mod text;
mod thumb_bar;
mod thumb_bars;
mod window_marks;
mod wire;

pub(crate) use admission::{Refusal, RefusalTally};
pub(crate) use appbar_copy::{APPBAR_COPY_SIZE, APPBAR_DATA_SIZE, AppbarData, AppbarRoute, appbar_route};
pub(crate) use appbar_exchange::{ExchangeHands, exchange};
pub(crate) use appbar_query::{AutoHideSlot, auto_hide_answer};
pub(crate) use badge_message::{
    BadgeMessage, OVERLAY_DESCRIPTION_MESSAGE, OVERLAY_MESSAGE, PROGRESS_STATE_MESSAGE, PROGRESS_VALUE_MESSAGE, ProgressState,
    THUMB_BAR_ADD_MESSAGE, THUMB_BAR_IMAGES_MESSAGE, THUMB_BAR_UPDATE_MESSAGE, decode_badge_message,
};
pub(crate) use badge_pacing::BadgePacer;
pub(crate) use badge_replay::{Replay, ReplayPlan};
pub(crate) use badges::{BadgeBook, BadgeChange, BadgeRecord, Progress, REPLAY_GRACE};
pub(crate) use banners::{BalloonFate, BannerStack, balloon_fate, balloon_unread};
pub(crate) use clicks::{CallbackPost, LastClick, TrayGesture, callback_posts, click_gesture};
pub(crate) use drag::{DragGround, DropAim, ScreenBox, aim, drop_move, lifts, marker_slot};
pub(crate) use face_menu::{FaceMenu, FaceMenuHold, MenuHold, MenuSignal};
pub(crate) use menu_popup::{FaceOrder, WindowLook};
pub(crate) use forward::{DRAIN_WAIT, ForwardQueue, NOTICE_TIMEOUT, REQUEST_TIMEOUT, REQUEST_WAIT, Routing};
pub(crate) use identity::{LiveIconKey, ProcessStamp, TrayFacts, handle_bits, same_program};
pub(crate) use inbox::take_payload;
pub(crate) use live_icon::{LiveIcon, TrayPicture};
pub(crate) use model::{Change, TrayModel};
pub(crate) use pacing::{PaceStep, PublishPacer};
pub(crate) use places::{PlaceFacts, TrayArrangement, arrange, join_place, place_move};
pub(crate) use probe_detail::{ProbeCalls, probe_notes_detail};
pub(crate) use promoted::{PromotedEntry, windows_promotes};
pub(crate) use rect_answer::RectBook;
pub(crate) use reink::{relative_luminance, reinked, wants_reink};
pub(crate) use role::{FIRST_RECHECK, RoleAction, RoleHold, SECOND_RECHECK, TrayLook};
pub(crate) use section::{description_of, section_data};
pub(crate) use self_probe::{
    ExplorerAnswer, IconProbe, PROBE_STATE, PROBE_UID, ProbeLook, ProbePlace, ProbeReading, ProbeSighting, probe_guid, probe_sighting,
};
pub(crate) use system_icons::{WindowsIcon, duplicates_hexway, windows_icon};
pub(crate) use text::SenderPath;
pub(crate) use thumb_bar::{ButtonCall, ImageStrip, decode_buttons, decode_image_list};
pub(crate) use thumb_bars::{
    BUTTON_DISABLED, BUTTON_DISMISSES, BUTTON_HIDDEN, BUTTON_NO_PLATE, BUTTON_SHOWS_ONLY, ThumbBar, ThumbBars, ThumbButton,
};
pub(crate) use window_marks::{FULLSCREEN_MARK_MESSAGE, MarkRequest, WindowMark, WindowMarks, fullscreen_request, tab_request};
pub(crate) use wire::{PayloadKind, payload_kind};
#[cfg(test)]
pub(crate) use {
    admission::admit,
    appbar_copy::{appbar_copy, rect_read_back},
    appbar_exchange::Exchanged,
    badges::{MOST_BADGES, MOST_BADGES_PER_PROCESS, Overlay},
    thumb_bars::MOST_THUMB_BARS,
    window_marks::MOST_MARKED,
    forward::{Pushed, routing},
    icon_message::{IconMessage, TrayCommand, decode_icon_message},
    rect_request::{RectPart, RectRequest, decode_rect_request, rect_reply},
    role::{REBROADCAST_SPACING, REORDER_SPACING, RETAKE_DELAY, STAND_ASIDE_LIMIT},
    self_probe::ProbeRule,
};
