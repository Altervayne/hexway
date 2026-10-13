//! One icon as the tray holds it while it lives: who owns it, how its app
//! wants to be called back, its picture as the tray's own copy, its tooltip
//! as cleaned lines, whether the app hides it, the balloon it last asked for,
//! and when it arrived. Nothing here is ever written anywhere.

// -- Crate Imports --
use super::icon_message::IconMessage;
use super::identity::{LiveIconKey, ProcessStamp};
use super::model::Change;
use super::text::SenderPath;
use crate::ui::copy::ShownText;

/// The state bit an app hides its icon with.
const NIS_HIDDEN: u32 = 0x1;

/// An icon's picture: the tray's own copy, or none it could read.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum TrayPicture<P> {
    Copied(P),
    /// No picture came, or the one that came would not copy.
    Unavailable,
}

/// A balloon an app asked for: shown by Windows through pass-through, kept
/// here for the unread dot and for when Hexway must show it itself.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct BalloonNote {
    /// Rises with every balloon the tray takes, so a newer one is told apart.
    pub(crate) serial: u64,
    pub(crate) title: ShownText,
    pub(crate) text: ShownText,
    /// `NIIF_*` as sent.
    pub(crate) flags: u32,
}

/// One live icon.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct LiveIcon<P> {
    pub(crate) key: LiveIconKey,
    /// The window the app is called back at, as a 32-bit handle value.
    pub(crate) owner: u32,
    pub(crate) uid: u32,
    /// The owner window's process when the icon was added.
    pub(crate) process: ProcessStamp,
    /// The program the sender named when it added the icon.
    pub(crate) program: Option<SenderPath>,
    /// 0, 3 or 4, as the app last set it.
    pub(crate) version: u32,
    /// The message the app is called back with, at least `WM_USER`.
    pub(crate) callback: Option<u32>,
    pub(crate) picture: TrayPicture<P>,
    /// Rises with every new picture, so a cached decode is known stale.
    pub(crate) picture_serial: u64,
    pub(crate) tip: Vec<ShownText>,
    /// A version 4 icon that wants Hexway's tooltip rather than its own popup.
    pub(crate) shows_tip: bool,
    /// The app hides it (`NIS_HIDDEN`): it keeps its place and draws nothing.
    pub(crate) hidden: bool,
    pub(crate) balloon: Option<BalloonNote>,
    /// Rises each time the app hands the focus back to the tray.
    pub(crate) focus_asked: u64,
    /// The order icons with no place of their own take.
    pub(crate) arrival: u64,
}

/// Write what `message` names onto `icon`. Returns what changed.
pub(super) fn fill<P>(
    icon: &mut LiveIcon<P>,
    message: &IconMessage,
    serials: &mut u64,
    copy_picture: &mut dyn FnMut(u32) -> Option<P>,
) -> Option<Change> {
    let before = (icon.hidden, icon.tip.clone(), icon.shows_tip, icon.callback, icon.balloon.clone());
    if let Some(callback) = message.callback {
        icon.callback = Some(callback);
    }
    if let Some(tip) = &message.tip {
        icon.tip = tip.clone();
        icon.shows_tip = message.shows_tip;
    }
    if let Some((state, mask)) = message.state {
        if mask & NIS_HIDDEN != 0 {
            icon.hidden = state & NIS_HIDDEN != 0;
        }
    }
    if let Some(balloon) = &message.balloon {
        icon.balloon = if balloon.text.is_empty() && balloon.title.is_empty() {
            None
        } else {
            *serials += 1;
            Some(BalloonNote {
                serial: *serials,
                title: balloon.title.clone(),
                text: balloon.text.clone(),
                flags: balloon.flags,
            })
        };
    }
    let mut change = None;
    if let Some(bits) = message.icon {
        icon.picture = match (bits != 0).then(|| copy_picture(bits)).flatten() {
            Some(picture) => TrayPicture::Copied(picture),
            None => TrayPicture::Unavailable,
        };
        *serials += 1;
        icon.picture_serial = *serials;
        change = Some(Change::Picture);
    }
    let after = (icon.hidden, &icon.tip, icon.shows_tip, icon.callback, &icon.balloon);
    let structure = (before.0, &before.1, before.2, before.3, &before.4) != after;
    if structure { Some(Change::Structure) } else { change }
}
