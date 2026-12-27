//! What the open panel is given: the list as the store last had it, whether
//! previews are hidden, and the preview and thumbnails it asks for, read on
//! the store's worker and put on the device here. Nothing is read of an item
//! that is hidden, and every picture leaves the device as the panel closes.

// -- Std Imports --
use std::sync::Arc;

// -- Crate Imports --
use super::super::AppState;
use super::content_reader::{Look, LookAsk};
use super::now;
use super::panel_open::StartStand;
use crate::app::module_history::ThumbBook;
use crate::calendar::{ZoneProvider, wall_of_instant};
use crate::config::{HidePreviews, PanelFilter};
use crate::locale::TextKey;
use crate::platform::{ImagePixels, Monitor, WindowsZones, escape_key_held, presenting_known, presenting_now};
use crate::render::{DpiScale, LogicalSize};
use crate::ui::{
    BoardClock, BoardPanel, BoardPhase, BoardPreview, PREVIEW_WELL, PanelOutcome, StatusPanel, THUMB_SIDES, board_preview_key, board_thumb_key,
};

/// The panel's side of the application, kept from one opening to the next.
pub(super) struct BoardSide {
    /// The filter chosen last.
    pub(super) filter: PanelFilter,
    /// The filter the state's file holds, once it was read.
    pub(super) saved_filter: Option<PanelFilter>,
    /// What hid the previews before the panel hid them all.
    pub(super) shown_before: Option<HidePreviews>,
    /// Whether the panel's own timer runs.
    pub(super) stepping: bool,
    /// The screen it is centred on, when it opened from no bar.
    pub(super) screen: Option<Monitor>,
    /// Where Start stood as it closed for the run under way.
    pub(super) start: Option<StartStand>,
    /// Esc closed the panel and is still down: it left, and keeps the focus.
    pub(super) escape_down: bool,
    /// The scale it was last drawn at.
    pub(super) dpi: u32,
    /// The person asked for the ask from the list, to turn recording on, and
    /// the panel is still open.
    pub(super) asking: bool,
    /// The person agreed to keep copies, and none has come since.
    pub(super) first_copy_due: bool,
    /// What was not done as the panel had closed, to be said as it opens.
    pub(super) unsaid: Option<TextKey>,
    /// What the store read for it and is not taken yet.
    pub(super) looks: Vec<Look>,
    thumbs: ThumbBook,
    /// The item whose preview is on the device.
    preview: Option<u64>,
}

impl Default for BoardSide {
    fn default() -> BoardSide {
        BoardSide {
            filter: PanelFilter::All,
            saved_filter: None,
            shown_before: None,
            stepping: false,
            screen: None,
            start: None,
            escape_down: false,
            dpi: 96,
            asking: false,
            first_copy_due: false,
            unsaid: None,
            looks: Vec::new(),
            thumbs: ThumbBook::default(),
            preview: None,
        }
    }
}

impl BoardSide {
    /// Another opening: an answer to the one before is let go.
    pub(super) fn renew(&mut self) {
        self.asking = false;
        self.thumbs.new_epoch();
    }

    /// Its pictures show no more: the device's keys to drop.
    fn put_away(&mut self) -> Vec<u64> {
        let mut dropped = self.thumbs.close();
        dropped.extend(self.preview.take().map(board_preview_key));
        self.looks.clear();
        dropped
    }
}

/// The moment now, with what local time adds to it.
pub(super) fn board_clock() -> BoardClock {
    let now = now();
    let instant = i64::try_from(now / 1000).unwrap_or(0);
    BoardClock { now, offset: wall_of_instant(WindowsZones.local().as_ref(), instant) - instant }
}

/// What a frame around a picture of `sides` leaves of it, in device pixels.
fn inside(sides: LogicalSize, dpi: u32) -> (u32, u32) {
    let scale = DpiScale::from_dots_per_inch(dpi);
    let side = |length: f32| (scale.logical_to_physical(length) - 2).max(1) as u32;
    (side(sides.width), side(sides.height))
}

/// Whether rows are hidden as `set`, and whether a presentation is why.
fn hides(set: HidePreviews, presenting: impl FnOnce() -> bool) -> (bool, bool) {
    match set {
        HidePreviews::Always => (true, false),
        HidePreviews::Never => (false, false),
        HidePreviews::Presenting => {
            let presenting = presenting();
            (presenting, presenting)
        }
    }
}

impl AppState {
    /// Hide what `panel` lists as the settings say. As it is `opening` Windows
    /// is asked, for a short bounded time; after, its last answer stands.
    pub(super) fn hide_as_set(&self, panel: &mut BoardPanel, opening: bool) -> bool {
        let set = self.settings_app.hexboard.board_settings().hide_previews;
        let (hidden, presenting) = hides(set, if opening { presenting_now } else { presenting_known });
        panel.set_hidden(hidden, presenting)
    }

    /// Give `panel` the list, or the ask until the person has answered it; it
    /// waits while the store has not read the list yet.
    pub(super) fn fill_board(&self, panel: &mut BoardPanel) -> PanelOutcome {
        if !self.hexboard.shows_ask(&self.settings_app.hexboard.board_settings()) {
            let listed = self.hexboard.model.as_ref().map(|model| Arc::clone(&model.listed));
            return listed.map_or_else(PanelOutcome::default, |listed| panel.set_listed(listed));
        }
        let shows = panel.phase() != BoardPhase::Welcome;
        if shows {
            panel.show_welcome();
        }
        let redraw = panel.offer_win_v(self.win_v_offer()) | shows;
        PanelOutcome { redraw, ..PanelOutcome::default() }
    }

    /// The list, the settings or what was read changed, or the panel moved
    /// on: it shows that, and what it lacks then is asked for. Drawn again
    /// when it changed, or when `pictured`.
    pub(in crate::app::state) fn refresh_board(&mut self, pictured: bool) {
        if !self.board_open() {
            return;
        }
        if self.hexboard.store.is_none() {
            self.open_hexboard_store();
        }
        let Some(StatusPanel::Hexboard(mut panel)) = self.status_flyout.panel.take() else {
            return;
        };
        let mut outcome = self.fill_board(&mut panel);
        outcome.redraw |= panel.set_notes(self.board_notes()) | self.follow_board_steps(&mut panel);
        if panel.take_covered() {
            self.drop_board_pictures();
        }
        self.hexboard.board.filter = panel.filter();
        self.ask_for_board(&panel);
        self.status_flyout.panel = Some(StatusPanel::Hexboard(panel));
        outcome.redraw |= pictured;
        self.act_on_panel_outcome(outcome);
    }

    /// Whether the person presents may have changed: the panel hides or shows
    /// previews by it.
    pub(in crate::app::state) fn follow_board_hiding(&mut self) {
        if !self.board_open() {
            return;
        }
        let Some(StatusPanel::Hexboard(mut panel)) = self.status_flyout.panel.take() else {
            return;
        };
        let hidden = self.hide_as_set(&mut panel, false);
        self.status_flyout.panel = Some(StatusPanel::Hexboard(panel));
        if hidden {
            self.refresh_board(true);
        }
    }

    /// Have the store read what `panel` would show and does not have.
    fn ask_for_board(&mut self, panel: &BoardPanel) {
        let device = &self.render_device;
        let wants = panel.wants(|key| device.holds_image(key));
        let side = &mut self.hexboard;
        let dpi = side.board.dpi;
        let Some(store) = side.store.as_mut() else {
            return;
        };
        if let Some(id) = wants.preview {
            store.look(LookAsk::Preview { id, well: inside(PREVIEW_WELL, dpi) });
        }
        // Scrolled past, a row is asked for no more: one batch at a time.
        if !store.looks.awaits_thumbs() {
            let book = &mut side.board.thumbs;
            book.begin_round();
            let ids = wants.thumbs.into_iter().filter(|id| {
                let key = board_thumb_key(*id);
                book.ask(key, device.holds_image(key))
            });
            let ids = ids.collect();
            store.look(LookAsk::Thumbs { epoch: book.epoch(), ids, sides: inside(THUMB_SIDES, dpi) });
        }
    }

    /// Take what the store read for the panel, and refresh it.
    pub(super) fn take_board_news(&mut self) {
        let looks = std::mem::take(&mut self.hexboard.board.looks);
        self.refresh_board_page();
        if !self.board_open() {
            return;
        }
        let mut pictured = false;
        for look in looks {
            pictured |= match look {
                Look::Preview { id, preview, image } => self.take_preview(id, preview, image),
                Look::Thumbs { epoch, thumbs } => self.take_thumbs(epoch, thumbs),
            };
        }
        self.refresh_board(pictured);
    }

    fn take_preview(&mut self, id: u64, preview: BoardPreview, image: Option<ImagePixels>) -> bool {
        let Some(StatusPanel::Hexboard(panel)) = self.status_flyout.panel.as_mut() else {
            return false;
        };
        let shown = panel.wants(|_| false).preview == Some(id);
        let mut preview = preview;
        if let Some(image) = image.filter(|_| shown) {
            let before = self.hexboard.board.preview.replace(id);
            self.render_device.drop_images(&before.filter(|before| *before != id).map(board_preview_key).into_iter().collect::<Vec<_>>());
            if let Err(error) = self.render_device.upload_image(board_preview_key(id), &image) {
                eprintln!("hexway: a preview of the clipboard history is not shown: {error}");
                preview = BoardPreview::Nothing;
            }
        }
        if preview == BoardPreview::Nothing {
            self.render_device.mark_image_failed(board_preview_key(id));
        }
        panel.set_preview(id, preview)
    }

    fn take_thumbs(&mut self, epoch: u64, thumbs: Vec<(u64, Option<ImagePixels>)>) -> bool {
        let (book, device) = (&mut self.hexboard.board.thumbs, &self.render_device);
        let mut taken = false;
        for (id, image) in thumbs {
            let key = board_thumb_key(id);
            if !book.answered(key, epoch) {
                continue;
            }
            taken = true;
            match image.map(|image| device.upload_image(key, &image)) {
                Some(Ok(())) => device.drop_images(&book.keep(key)),
                Some(Err(_)) | None => {
                    book.fail(key);
                    device.mark_image_failed(key);
                }
            }
        }
        taken
    }

    /// The panel closed: its pictures leave the device.
    pub(in crate::app::state) fn board_closed(&mut self) {
        (self.hexboard.board.escape_down, self.hexboard.board.asking) = (false, false);
        self.end_board_acts();
        self.save_board_filter();
        self.drop_board_pictures();
    }

    pub(super) fn drop_board_pictures(&mut self) {
        let dropped = self.hexboard.board.put_away();
        if !self.render_device_lost {
            self.render_device.drop_images(&dropped);
        }
    }

    /// The clock ticked: the ages move on. An Esc whose release never came
    /// here ends the wait for it.
    pub(in crate::app::state) fn tick_board(&mut self) {
        if self.hexboard.board.escape_down && !escape_key_held() {
            return self.close_board(true);
        }
        let ticked = match self.status_flyout.panel.as_mut().filter(|_| self.status_flyout.visible) {
            Some(StatusPanel::Hexboard(panel)) => panel.tick(board_clock()),
            _ => return,
        };
        self.refresh_board(ticked);
    }
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::{BoardSide, hides, inside};
    use crate::config::HidePreviews;
    use crate::ui::{PREVIEW_WELL, THUMB_SIDES, board_preview_key, board_thumb_key};

    #[test]
    fn previews_hide_as_set_and_a_presentation_is_asked_about_only_then() {
        assert_eq!(hides(HidePreviews::Always, || panic!("not asked")), (true, false));
        assert_eq!(hides(HidePreviews::Never, || panic!("not asked")), (false, false));
        assert_eq!(hides(HidePreviews::Presenting, || true), (true, true));
        assert_eq!(hides(HidePreviews::Presenting, || false), (false, false));
    }

    #[test]
    fn a_picture_is_read_for_the_pixels_inside_its_frame() {
        assert_eq!((inside(THUMB_SIDES, 96), inside(THUMB_SIDES, 192)), ((38, 22), (78, 46)));
        assert_eq!(inside(PREVIEW_WELL, 144), (490, 274));
    }

    #[test]
    fn closing_gives_every_picture_up_and_lets_an_answer_on_its_way_go() {
        let mut side = BoardSide::default();
        assert!(side.thumbs.ask(board_thumb_key(4), false));
        let epoch = side.thumbs.epoch();
        assert!(side.thumbs.answered(board_thumb_key(4), epoch));
        assert!(side.thumbs.keep(board_thumb_key(4)).is_empty());
        side.preview = Some(7);
        assert_eq!(side.put_away(), [board_thumb_key(4), board_preview_key(7)]);
        assert!(!side.thumbs.answered(board_thumb_key(4), epoch));
        assert_eq!(side.preview, None);
    }
}
