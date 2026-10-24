//! What a preview card carries from its app beside its badges: the words the
//! app gave its overlay, and the buttons it added under its preview (a
//! player's previous, play, next). The buttons stand in a 32 row under the
//! card's title, 28 square and 2 apart, centred, each the app's 16 picture
//! one pixel to one pixel. A button's plate shows while it is hovered or
//! pressed, never on one with no background; a disabled one draws at 0.4
//! with no plate and does nothing, as does a button that only shows. Cards
//! only: a list of windows shows no toolbar, as on Windows. While any card
//! in the panel has buttons, every card grows the row, so titles stay level.

// -- Crate Imports --
use super::flyout::WindowFlyout;
use super::rows::FlyoutRow;
use crate::render::theme::Palette;
use crate::render::{DpiScale, Error as RenderError, Fill, LogicalRect, RenderContext};

/// A button's side, the gap between buttons, and its picture's side.
const BUTTON: f32 = 28.0;
const BUTTON_GAP: f32 = 2.0;
const PICTURE: f32 = 16.0;
/// What a disabled button's picture draws at.
const DISABLED_OPACITY: f32 = 0.4;

/// A button's picture: the app's icon, decoded per size from its toolbar's
/// change `sequence` in the take `epoch`, or an image of its list, uploaded
/// under its key at the list's own size.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ThumbPicture {
    Icon { epoch: u64, sequence: u64, slot: u32 },
    Image(u64),
}

/// One button as a card shows it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ThumbButtonShown {
    pub id: u32,
    pub picture: Option<ThumbPicture>,
    /// The app's words for it, shown on the hover card.
    pub tip: Option<String>,
    pub disabled: bool,
    /// It takes a plate when hovered or pressed.
    pub plate: bool,
    /// A click sends it; one that only shows takes none.
    pub interactive: bool,
    /// A click closes the preview too.
    pub dismiss: bool,
}

impl ThumbButtonShown {
    /// Whether a click on it reaches its app.
    pub(super) fn takes_clicks(&self) -> bool {
        self.interactive && !self.disabled
    }
}

/// What a window's card carries beside its badges.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct WindowCard {
    /// The words its overlay came with.
    pub description: Option<String>,
    /// Its toolbar's shown buttons, in order.
    pub buttons: Vec<ThumbButtonShown>,
}

/// The key the picture of `picture` keeps at `pixels`, apart from every
/// other image.
pub fn thumb_picture_key(picture: ThumbPicture, pixels: u32) -> u64 {
    match picture {
        ThumbPicture::Icon { epoch, sequence, slot } => hashed(b"thumb", [epoch, sequence, u64::from(slot) << 32 | u64::from(pixels)]),
        ThumbPicture::Image(key) => key,
    }
}

/// The key image `index` of a toolbar's list keeps, from its change
/// `sequence` in the take `epoch`.
pub fn thumb_image_key(epoch: u64, sequence: u64, index: u32) -> u64 {
    hashed(b"strip", [epoch, sequence, u64::from(index)])
}

fn hashed(seed: &[u8], numbers: [u64; 3]) -> u64 {
    let mut hash: u64 = 0xcbf2_9ce4_8422_2325;
    for byte in seed.iter().copied().chain(numbers.iter().flat_map(|number| number.to_le_bytes())) {
        hash ^= u64::from(byte);
        hash = hash.wrapping_mul(0x0000_0100_0000_01b3);
    }
    hash
}

/// What `count` buttons take along their row.
pub(super) fn toolbar_width(count: usize) -> f32 {
    count as f32 * BUTTON + count.saturating_sub(1) as f32 * BUTTON_GAP
}

/// The boxes of `count` buttons in `row`, centred along it.
pub(super) fn button_boxes(row: LogicalRect, count: usize) -> Vec<LogicalRect> {
    let total = toolbar_width(count);
    let left = (row.left + row.right) / 2.0 - total / 2.0;
    let top = (row.top + row.bottom) / 2.0 - BUTTON / 2.0;
    (0..count)
        .map(|index| {
            let at = left + index as f32 * (BUTTON + BUTTON_GAP);
            LogicalRect { left: at, top, right: at + BUTTON, bottom: top + BUTTON }
        })
        .collect()
}

/// The picture's box, centred in its button's.
fn picture_box(button: LogicalRect, scale: DpiScale) -> LogicalRect {
    let (left, top) = (scale.snap(button.left + (BUTTON - PICTURE) / 2.0), scale.snap(button.top + (BUTTON - PICTURE) / 2.0));
    LogicalRect { left, top, right: left + PICTURE, bottom: top + PICTURE }
}

/// The card a window row carries.
pub(super) fn card_of(row: Option<&FlyoutRow>) -> Option<&WindowCard> {
    match row {
        Some(FlyoutRow::Window { card, .. }) => Some(card),
        _ => None,
    }
}

impl WindowFlyout {
    /// The toolbar button under `position` while the windows show as cards:
    /// its row and its place among the card's buttons.
    pub(super) fn toolbar_button_at(&self, position: crate::render::LogicalPoint) -> Option<(usize, usize)> {
        self.cards?;
        self.boxes().into_iter().find_map(|(index, card)| {
            let buttons = &card_of(self.rows.get(index))?.buttons;
            let row = super::cards::toolbar_row_of(card, self.grown)?;
            button_boxes(row, buttons.len()).iter().position(|button| button.contains(position)).map(|slot| (index, slot))
        })
    }

    /// New rows came: a hovered button the rows no longer hold, or a
    /// pressed one no row's window holds by its id, is let go.
    pub(super) fn keep_toolbar_pointer(&mut self) {
        let hovered = self.toolbar.hovered.filter(|hit| self.toolbar_button(*hit).is_some());
        let pressed = self.toolbar.pressed.filter(|pressed| self.pressable(*pressed).is_some());
        self.toolbar = ToolbarPointer { hovered, pressed };
    }

    /// The window and id of the button at `hit`.
    pub(super) fn button_ids(&self, hit: (usize, usize)) -> Option<(u64, u32)> {
        let FlyoutRow::Window { id, .. } = self.rows.get(hit.0)? else {
            return None;
        };
        Some((*id, self.toolbar_button(hit)?.id))
    }

    /// The button of window `window` with `id`, while it takes clicks.
    pub(super) fn pressable(&self, (window, id): (u64, u32)) -> Option<&ThumbButtonShown> {
        self.rows.iter().find_map(|row| match row {
            FlyoutRow::Window { id: shown, card, .. } if *shown == window => {
                card.buttons.iter().find(|button| button.id == id).filter(|button| button.takes_clicks())
            }
            _ => None,
        })
    }

    /// The toolbar button `hit` names, when there is one.
    pub(super) fn toolbar_button(&self, (index, slot): (usize, usize)) -> Option<&ThumbButtonShown> {
        card_of(self.rows.get(index))?.buttons.get(slot)
    }

    /// The hovered toolbar button's place in window DIPs and its app's words
    /// for it, for the hover card: its window and id.
    pub fn hovered_toolbar_button(&self) -> Option<(LogicalRect, u64, u32)> {
        let (index, slot) = self.toolbar.hovered?;
        let card = self.boxes().into_iter().find(|(row, _)| *row == index)?.1;
        let FlyoutRow::Window { id, card: window_card, .. } = self.rows.get(index)? else {
            return None;
        };
        let button = window_card.buttons.get(slot)?;
        let rect = *button_boxes(super::cards::toolbar_row_of(card, self.grown)?, window_card.buttons.len()).get(slot)?;
        button.tip.as_ref().map(|_| (rect, *id, button.id))
    }

    /// The words the hovered toolbar button of window `window` with `id`
    /// shows.
    pub fn toolbar_tip(&self, window: u64, id: u32) -> Option<String> {
        self.rows.iter().find_map(|row| match row {
            FlyoutRow::Window { id: shown, card, .. } if *shown == window => {
                card.buttons.iter().find(|button| button.id == id).and_then(|button| button.tip.clone())
            }
            _ => None,
        })
    }

    /// The card's toolbar in its box `card`, at row `index`.
    pub(super) fn draw_toolbar(
        &self,
        context: &mut RenderContext<'_>,
        palette: &Palette,
        index: usize,
        card: LogicalRect,
    ) -> Result<(), RenderError> {
        let (Some(window_card), Some(row)) = (card_of(self.rows.get(index)), super::cards::toolbar_row_of(card, self.grown)) else {
            return Ok(());
        };
        let scale = context.dpi_scale();
        let pixels = scale.logical_to_physical(PICTURE).max(1) as u32;
        for (slot, (button, rect)) in window_card.buttons.iter().zip(button_boxes(row, window_card.buttons.len())).enumerate() {
            let pressed = self.toolbar.pressed.is_some() && self.toolbar.pressed == self.button_ids((index, slot));
            let hovered = self.toolbar.hovered == Some((index, slot));
            if button.plate && button.takes_clicks() && (hovered || pressed) {
                let fill = if pressed { palette.surface_pressed } else { palette.surface_control };
                context.fill_shape(&self.plate(rect, 6.0), Fill::Solid(fill))?;
            }
            if let Some(picture) = button.picture {
                let opacity = if button.disabled { DISABLED_OPACITY } else { 1.0 };
                context.draw_image(thumb_picture_key(picture, pixels), picture_box(rect, scale), opacity)?;
            }
        }
        Ok(())
    }
}

/// Where the pointer is on the cards' toolbars: the button hovered, by row
/// and place, and the one pressed, by its window and id, so a refresh that
/// moves the buttons never turns a press into a click on another.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(super) struct ToolbarPointer {
    pub(super) hovered: Option<(usize, usize)>,
    pub(super) pressed: Option<(u64, u32)>,
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::{ThumbButtonShown, ThumbPicture, WindowCard, button_boxes, picture_box, thumb_image_key, thumb_picture_key};
    use crate::config::BarStyle;
    use crate::locale::Catalog;
    use crate::render::{DpiScale, LogicalPoint, LogicalRect};
    use crate::ui::bar::overlay_picture_key;
    use crate::ui::popups::cards::CardLayout;
    use crate::ui::popups::flyout::WindowFlyout;
    use crate::ui::popups::flyout_events::{FlyoutChoice, FlyoutPointer};
    use crate::ui::popups::rows::FlyoutRow;

    fn button(id: u32, disabled: bool, interactive: bool) -> ThumbButtonShown {
        ThumbButtonShown { id, picture: None, tip: Some(format!("Button {id}")), disabled, plate: true, interactive, dismiss: false }
    }

    /// A preview of two windows, the second with `buttons`, as cards.
    fn preview(buttons: Vec<ThumbButtonShown>) -> WindowFlyout {
        let row = |id: u64, buttons: Vec<ThumbButtonShown>| FlyoutRow::Window {
            id,
            own_icon: None,
            icon: None,
            initial: 'P',
            title: format!("Window {id}"),
            active: false,
            hung: false,
            closable: true,
            badge: Default::default(),
            card: WindowCard { description: None, buttons },
        };
        WindowFlyout::preview(vec![row(1, Vec::new()), row(2, buttons)], BarStyle::Premium, None, CardLayout::Row, Catalog::english())
    }

    /// The middle of button `slot` of the card at row `index`.
    fn middle_of(flyout: &WindowFlyout, index: usize, slot: usize) -> LogicalPoint {
        let card = flyout.boxes().into_iter().find(|(row, _)| *row == index).expect("a card").1;
        let count = super::card_of(flyout.rows.get(index)).expect("a window").buttons.len();
        let rect = button_boxes(crate::ui::popups::cards::toolbar_row_of(card, flyout.grown).expect("a toolbar"), count)[slot];
        LogicalPoint { x: (rect.left + rect.right) / 2.0, y: (rect.top + rect.bottom) / 2.0 }
    }

    #[test]
    fn a_click_on_a_button_sends_its_id_and_never_chooses_the_card() {
        let mut flyout = preview(vec![button(7, false, true), button(8, false, true)]);
        assert!(flyout.grown.toolbar, "every card grows the row");
        let at = middle_of(&flyout, 1, 1);
        assert!(flyout.on_pointer(FlyoutPointer::Moved(at)).redraw, "the plate shows");
        assert_eq!(flyout.hovered_toolbar_button().map(|(_, window, id)| (window, id)), Some((2, 8)));
        assert_eq!(flyout.toolbar_tip(2, 8).as_deref(), Some("Button 8"));
        flyout.on_pointer(FlyoutPointer::Pressed(at));
        let outcome = flyout.on_pointer(FlyoutPointer::Released(at));
        assert_eq!(outcome.choice, Some(FlyoutChoice::ThumbButton { window: 2, id: 8, dismiss: false }));
        let first = middle_of(&flyout, 1, 0);
        flyout.on_pointer(FlyoutPointer::Pressed(first));
        assert_eq!(flyout.on_pointer(FlyoutPointer::Released(at)).choice, None, "released on another button");
        assert_eq!(flyout.toolbar_button_at(middle_of(&flyout, 1, 0)), Some((1, 0)));
        assert!(flyout.on_pointer(FlyoutPointer::Exited).redraw);
        assert_eq!(flyout.hovered_toolbar_button(), None);
    }

    #[test]
    fn a_disabled_or_shown_only_button_takes_no_click_and_still_keeps_the_card_from_one() {
        for (disabled, interactive) in [(true, true), (false, false)] {
            let mut flyout = preview(vec![button(7, disabled, interactive)]);
            let at = middle_of(&flyout, 1, 0);
            flyout.on_pointer(FlyoutPointer::Pressed(at));
            assert_eq!(flyout.on_pointer(FlyoutPointer::Released(at)).choice, None, "{disabled} {interactive}");
        }
    }

    /// `flyout`'s rows with the second window's buttons made `buttons`.
    fn with_buttons(flyout: &WindowFlyout, buttons: Vec<ThumbButtonShown>) -> Vec<FlyoutRow> {
        let mut rows = flyout.rows.clone();
        if let FlyoutRow::Window { card, .. } = &mut rows[1] {
            card.buttons = buttons;
        }
        rows
    }

    #[test]
    fn a_press_held_through_a_refresh_clicks_only_its_own_button_while_it_takes_clicks() {
        let mut flyout = preview(vec![button(7, false, true), button(8, false, true)]);
        let at = middle_of(&flyout, 1, 1);
        flyout.on_pointer(FlyoutPointer::Pressed(at));
        let swapped = with_buttons(&flyout, vec![button(8, false, true), button(7, false, true)]);
        flyout.set_rows(swapped);
        assert_eq!(flyout.on_pointer(FlyoutPointer::Released(at)).choice, None, "button 7 sits there now: no click on it");
        for changed in [vec![button(7, false, true), button(8, true, true)], vec![button(7, false, true)]] {
            let mut flyout = preview(vec![button(7, false, true), button(8, false, true)]);
            flyout.on_pointer(FlyoutPointer::Pressed(at));
            let rows = with_buttons(&flyout, changed);
            flyout.set_rows(rows);
            assert_eq!(flyout.on_pointer(FlyoutPointer::Released(at)).choice, None, "disabled or hidden mid-press");
        }
        let mut flyout = preview(vec![button(7, false, true), button(8, false, true)]);
        flyout.on_pointer(FlyoutPointer::Pressed(at));
        let still = with_buttons(&flyout, vec![button(7, false, true), button(8, true, true)]);
        flyout.toolbar.pressed = Some((2, 8));
        flyout.rows = still;
        assert_eq!(flyout.on_pointer(FlyoutPointer::Released(at)).choice, None, "checked again on release");
    }

    #[test]
    fn new_rows_keep_the_pointer_on_a_button_they_still_hold_and_let_go_of_one_gone() {
        let mut flyout = preview(vec![button(7, false, true), button(8, false, true)]);
        let at = middle_of(&flyout, 1, 1);
        flyout.on_pointer(FlyoutPointer::Moved(at));
        flyout.on_pointer(FlyoutPointer::Pressed(at));
        let rows = flyout.rows.clone();
        flyout.set_rows(rows);
        assert_eq!(flyout.on_pointer(FlyoutPointer::Released(at)).choice, Some(FlyoutChoice::ThumbButton { window: 2, id: 8, dismiss: false }));
        flyout.on_pointer(FlyoutPointer::Moved(at));
        let mut fewer = flyout.rows.clone();
        if let FlyoutRow::Window { card, .. } = &mut fewer[1] {
            card.buttons.truncate(1);
        }
        flyout.set_rows(fewer);
        assert_eq!(flyout.hovered_toolbar_button(), None, "that button went");
    }

    #[test]
    fn seven_buttons_fill_the_thumbnail_s_width_and_fewer_stay_centred() {
        let row = LogicalRect { left: 100.0, top: 200.0, right: 324.0, bottom: 232.0 };
        let seven = button_boxes(row, 7);
        assert_eq!((seven[0].left, seven[6].right), (108.0, 316.0), "7 x 28 + 6 x 2 = 208");
        assert_eq!((seven[0].top, seven[0].bottom), (202.0, 230.0));
        assert_eq!(seven[1].left - seven[0].right, 2.0);
        let one = button_boxes(row, 1);
        assert_eq!((one[0].left, one[0].right), (198.0, 226.0), "centred");
        assert!(button_boxes(row, 0).is_empty());
    }

    #[test]
    fn a_picture_sits_centred_on_the_device_grid() {
        let button = LogicalRect { left: 100.3, top: 10.0, right: 128.3, bottom: 38.0 };
        let at = picture_box(button, DpiScale::from_dots_per_inch(96));
        assert_eq!((at.left, at.top, at.width()), (106.0, 16.0, 16.0));
    }

    #[test]
    fn each_picture_keeps_its_own_key() {
        let icon = |sequence: u64, slot: u32| ThumbPicture::Icon { epoch: 1, sequence, slot };
        assert_ne!(thumb_picture_key(icon(1, 0), 16), thumb_picture_key(icon(1, 1), 16));
        assert_ne!(thumb_picture_key(icon(1, 0), 16), thumb_picture_key(icon(2, 0), 16));
        assert_ne!(thumb_picture_key(icon(1, 0), 16), thumb_picture_key(icon(1, 0), 24));
        assert_ne!(thumb_picture_key(icon(1, 0), 16), thumb_picture_key(ThumbPicture::Icon { epoch: 2, sequence: 1, slot: 0 }, 16));
        assert_ne!(thumb_picture_key(icon(1, 0), 16), overlay_picture_key(1, 1, 16));
        assert_eq!(thumb_picture_key(ThumbPicture::Image(42), 16), 42, "a list's image keeps the key it was uploaded under");
        assert_ne!(thumb_image_key(1, 1, 0), thumb_picture_key(icon(1, 0), 0));
        assert_ne!(thumb_image_key(1, 1, 0), thumb_image_key(1, 2, 0));
    }
}
