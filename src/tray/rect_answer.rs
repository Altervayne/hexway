//! Where an icon is, answered from Hexway's own layout: an app asks
//! (`Shell_NotifyIconGetRect`) to place its own menu or popup, and Explorer's
//! answer would name a tray that is not on screen. The bar writes where it
//! last drew each icon, the chevron and the tray's first cell into a
//! `RectBook`; an icon on the bar answers with its cell, a hidden one with
//! the chevron it hides behind, and with neither drawn the tray's place.

// -- Crate Imports --
use super::identity::LiveIconKey;
use super::model::TrayModel;
use super::rect_request::{RectRequest, rect_reply};

/// A rectangle in screen pixels: left, top, right, bottom.
pub(crate) type ScreenRect = (i32, i32, i32, i32);

/// Where the bar last drew the tray's parts.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) struct RectBook {
    /// Each icon drawn on the bar, with its cell.
    pub(crate) cells: Vec<(LiveIconKey, ScreenRect)>,
    pub(crate) chevron: Option<ScreenRect>,
    /// The tray's first cell's place when nothing of the tray draws.
    pub(crate) anchor: Option<ScreenRect>,
}

/// The reply to `request`, or `None` for an icon the tray does not hold or a
/// tray the bar has not drawn: the app then hears that its call failed.
pub(crate) fn answer_rect<P: Clone>(model: &TrayModel<P>, book: &RectBook, request: &RectRequest) -> Option<u32> {
    let icon = model.find(request.owner, request.uid, request.guid).or_else(|| {
        // An app may ask by its window and id for an icon it named by GUID.
        let named = |icon: &&super::live_icon::LiveIcon<P>| icon.owner == request.owner && icon.uid == request.uid;
        model.icons().iter().find(named).filter(|_| request.guid.is_none() && request.owner != 0)
    })?;
    let cell = book.cells.iter().find(|(key, _)| *key == icon.key).map(|(_, rect)| *rect);
    let rect = cell.or(book.chevron).or(book.anchor)?;
    Some(rect_reply(request.part, rect))
}
