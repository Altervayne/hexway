//! An app's badges on the window list's surfaces. A card's title row grows
//! from 32 to 44 while any card in the panel shows progress, its overlay's
//! words or a minimized window's image, and stays grown while the surface is
//! open; under the title sit "Minimized", the progress words, then the
//! overlay's, in `Caption`, `text_tertiary`. On a list's window and app rows the words trail at the
//! row's end and the title trims before them. The overlay icon sits on the
//! row's icon corner, 12 on a 16 icon and 16 on a 24, half seen on a window
//! that stopped responding. An overlay arrives
//! here already left out while Focus or Windows' own switch hide it. A row
//! holds the plate of the call it makes, glowing from its bottom, where its
//! lane runs; it arrives still, and none during Focus.

// -- Crate Imports --
use super::card_toolbar::card_of;
use super::cards::CardRows;
use super::flyout::WindowFlyout;
use super::rows::FlyoutRow;
use crate::config::{BarStyle, DockEdge};
use crate::render::theme::Palette;
use crate::render::{DpiScale, Error as RenderError, LogicalRect, RenderContext, TextAlignment, TextStyle};
use crate::ui::bar::{
    CallPlate, OverlayShown, ProgressShown, SlotBadge, call_plate, corner_rect, draw_call_plate, draw_overlay, overlay_opacity,
};
use crate::ui::copy::{PREVIEW_MINIMIZED, progress_words};

/// The title line and the words under it in a grown title row.
const TITLE_LINE: (f32, f32) = (4.0, 24.0);
const WORDS_LINE: (f32, f32) = (24.0, 40.0);
/// A row's icon's inset from its start, and the gap a row's words leave
/// before the title.
const ICON_INSET: f32 = 8.0;
const WORDS_GAP: f32 = 8.0;

/// Whether any window row of `rows` shows its app's progress.
pub(super) fn rows_show_progress(rows: &[FlyoutRow]) -> bool {
    rows.iter().any(|row| matches!(row, FlyoutRow::Window { badge: SlotBadge { progress: Some(_), .. }, .. }))
}

/// The rows the cards of `rows` add: the words while a card shows progress
/// or its overlay's words, the toolbar while one has buttons.
pub(super) fn card_rows(rows: &[FlyoutRow]) -> CardRows {
    let cards = || rows.iter().filter_map(|row| card_of(Some(row)));
    CardRows {
        words: rows_show_progress(rows) || cards().any(|card| card.description.is_some()),
        toolbar: cards().any(|card| !card.buttons.is_empty()),
    }
}

/// The badges of `row`, when it has any.
fn row_badge(row: Option<&FlyoutRow>) -> SlotBadge {
    match row {
        Some(FlyoutRow::Window { badge, .. } | FlyoutRow::App { badge, .. }) => *badge,
        _ => SlotBadge::default(),
    }
}

/// The overlay `row` shows and its opacity: half on a window that stopped
/// responding.
fn row_overlay(row: Option<&FlyoutRow>) -> Option<(OverlayShown, f32)> {
    let hung = matches!(row, Some(FlyoutRow::Window { hung: true, .. } | FlyoutRow::App { hung: true, .. }));
    row_badge(row).overlay.map(|overlay| (overlay, overlay_opacity(hung)))
}

/// The progress words under a card's title show only while its row is
/// `grown`.
fn card_progress(badge: SlotBadge, grown: bool) -> Option<ProgressShown> {
    badge.progress.filter(|_| grown)
}

/// The box a card's title takes in `title_box`: its upper line while the
/// row is `grown`.
fn title_line(title_box: LogicalRect, grown: bool) -> LogicalRect {
    if !grown {
        return title_box;
    }
    LogicalRect { top: title_box.top + TITLE_LINE.0, bottom: title_box.top + TITLE_LINE.1, ..title_box }
}

/// The line under the title in a grown title row.
fn words_line(title_box: LogicalRect) -> LogicalRect {
    LogicalRect { top: title_box.top + WORDS_LINE.0, bottom: title_box.top + WORDS_LINE.1, ..title_box }
}

/// A list row's words `width` wide ending at `right` in `head`, and where
/// the title must end.
fn row_words_box(head: LogicalRect, right: f32, width: f32) -> (LogicalRect, f32) {
    let words = LogicalRect { left: right - width, right, ..head };
    (words, words.left - WORDS_GAP)
}

/// The overlay's corner on a row's icon of `side`, the icon `ICON_INSET` in
/// from `head`'s start and centred across it.
fn row_overlay_corner(head: LogicalRect, side: f32, scale: DpiScale) -> LogicalRect {
    let middle = (head.top + head.bottom) / 2.0;
    let left = head.left + ICON_INSET;
    let icon = LogicalRect { left, top: middle - side / 2.0, right: left + side, bottom: middle + side / 2.0 };
    let overlay_side = if side >= 24.0 { 16.0 } else { 12.0 };
    corner_rect(head, DockEdge::Bottom, icon, overlay_side, scale)
}

/// The plate of the call `row` makes on a `console` surface or a premium
/// one, glowing from the row's bottom, where its lane runs.
fn row_call_plate(row: Option<&FlyoutRow>, palette: &Palette, console: bool) -> Option<CallPlate> {
    let call = row_badge(row).call?;
    Some(call_plate(call.kind, palette, console, DockEdge::Bottom))
}

impl WindowFlyout {
    /// The rows the cards add now.
    pub(super) fn card_rows(&self) -> CardRows {
        card_rows(&self.rows)
    }

    /// The box a card's title takes in `title_box`: its upper line while the
    /// rows are grown.
    pub(super) fn card_title_line(&self, title_box: LogicalRect) -> LogicalRect {
        title_line(title_box, self.grown.words)
    }

    /// The card's words under its title, in `title_box`'s row: "Minimized"
    /// while it shows a minimized window's image, its progress words, then
    /// its overlay's words after them.
    pub(super) fn draw_card_words(
        &self,
        context: &mut RenderContext<'_>,
        palette: &Palette,
        index: usize,
        title_box: LogicalRect,
    ) -> Result<(), RenderError> {
        let mut line = words_line(title_box);
        if self.grown.words && self.shows_minimized(index) {
            let text = self.catalog.text(PREVIEW_MINIMIZED);
            context.draw_text(text, TextStyle::Caption, line, palette.text_tertiary, TextAlignment::Leading)?;
            line.left += context.measure_text(text, TextStyle::Caption).width.ceil() + WORDS_GAP;
        }
        let progress = card_progress(row_badge(self.rows.get(index)), self.grown.words);
        if let Some(progress) = progress.filter(|_| line.left < line.right) {
            let text = progress_words(progress, self.catalog);
            context.draw_text(&text, TextStyle::Caption, line, palette.text_tertiary, TextAlignment::Leading)?;
            line.left += context.measure_text(&text, TextStyle::Caption).width.ceil() + WORDS_GAP;
        }
        let description = card_of(self.rows.get(index)).and_then(|card| card.description.as_deref()).filter(|_| self.grown.words);
        match description {
            Some(words) if line.left < line.right => {
                context.draw_text(words, TextStyle::Caption, line, palette.text_tertiary, TextAlignment::Leading)
            }
            _ => Ok(()),
        }
    }

    /// A list row's progress words at `right`, its end; returns where the
    /// title must end.
    pub(super) fn draw_row_words(
        &self,
        context: &mut RenderContext<'_>,
        palette: &Palette,
        index: usize,
        head: LogicalRect,
        right: f32,
    ) -> Result<f32, RenderError> {
        let Some(progress) = row_badge(self.rows.get(index)).progress else {
            return Ok(right);
        };
        let text = progress_words(progress, self.catalog);
        let width = context.measure_text(&text, TextStyle::Caption).width.ceil();
        let (words, title_end) = row_words_box(head, right, width);
        context.draw_text(&text, TextStyle::Caption, words, palette.text_tertiary, TextAlignment::Trailing)?;
        Ok(title_end)
    }

    /// The plate of the call the row makes in `head`, under all it shows.
    pub(super) fn draw_row_call(&self, context: &mut RenderContext<'_>, palette: &Palette, index: usize, head: LogicalRect) -> Result<(), RenderError> {
        if let (Some(glass), Some(call)) = (self.glass.as_deref(), row_badge(self.rows.get(index)).call) {
            return self.draw_glass_call(context, (call.kind, self.selected == Some(index)), head, glass);
        }
        let Some(plate) = row_call_plate(self.rows.get(index), palette, self.style == BarStyle::Console) else {
            return Ok(());
        };
        draw_call_plate(context, &self.plate(head, 6.0), plate)
    }

    /// The row's overlay on its icon of `side`, the icon 8 in from `head`'s
    /// start and centred across it.
    pub(super) fn draw_row_overlay(&self, context: &mut RenderContext<'_>, index: usize, head: LogicalRect, side: f32) -> Result<(), RenderError> {
        let Some((overlay, opacity)) = row_overlay(self.rows.get(index)) else {
            return Ok(());
        };
        draw_overlay(context, overlay, row_overlay_corner(head, side, context.dpi_scale()), opacity)
    }
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::{
        card_progress, card_rows, row_badge, row_call_plate, row_overlay, row_overlay_corner, row_words_box, rows_show_progress,
        title_line, words_line,
    };
    use crate::config::BarStyle;
    use crate::locale::Catalog;
    use crate::render::{DpiScale, LogicalRect};
    use crate::render::Fill;
    use crate::render::theme::Palette;
    use crate::ui::bar::{CallKind, CallShown, LaneState, OverlayShown, ProgressShown, SlotBadge, call_plate};
    use crate::ui::popups::card_toolbar::{ThumbButtonShown, WindowCard};
    use crate::ui::popups::cards::CardRows;
    use crate::ui::popups::flyout::{FlyoutKind, WindowFlyout};
    use crate::ui::popups::rows::FlyoutRow;

    const OVERLAY: OverlayShown = OverlayShown { epoch: 1, sequence: 3, previous: None };
    const PROGRESS: ProgressShown = ProgressShown { state: LaneState::Normal, value: Some(9) };

    fn window(badge: SlotBadge, hung: bool) -> FlyoutRow {
        FlyoutRow::Window { id: 1, own_icon: None, icon: None, initial: 'A', title: "a".to_owned(), active: false, hung, closable: true, badge, card: Default::default() }
    }

    fn app(badge: SlotBadge, hung: bool) -> FlyoutRow {
        FlyoutRow::App { slot: 1, icon: None, initial: 'A', name: "a".to_owned(), windows: 1, attention: false, hung, badge }
    }

    fn rect(left: f32, top: f32, right: f32, bottom: f32) -> LogicalRect {
        LogicalRect { left, top, right, bottom }
    }

    #[test]
    fn only_a_window_row_s_progress_grows_the_cards() {
        let with = SlotBadge { overlay: None, progress: Some(PROGRESS), call: None };
        assert!(rows_show_progress(&[window(SlotBadge::default(), false), window(with, false)]));
        assert!(!rows_show_progress(&[window(SlotBadge { overlay: Some(OVERLAY), progress: None, call: None }, false)]));
        assert!(!rows_show_progress(&[app(with, false), FlyoutRow::NewWindow { slot: 1 }]), "an app row is no card");
        assert_eq!(row_badge(Some(&app(with, false))), with);
        assert_eq!(row_badge(Some(&FlyoutRow::NewWindow { slot: 1 })), SlotBadge::default());
        assert_eq!(row_badge(None), SlotBadge::default());
    }

    #[test]
    fn the_cards_grow_once_a_card_shows_progress_and_stay_grown_while_open() {
        let busy = || window(SlotBadge { overlay: None, progress: Some(PROGRESS), call: None }, false);
        let idle = || window(SlotBadge::default(), false);
        let open = |rows: Vec<FlyoutRow>| WindowFlyout::new(FlyoutKind::Picker, rows, BarStyle::Premium, None, Catalog::english());
        assert!(open(vec![idle(), busy()]).grown.words);
        let mut flyout = open(vec![idle()]);
        assert!(!flyout.grown.words);
        flyout.set_rows(vec![busy()]);
        assert!(flyout.grown.words);
        flyout.set_rows(vec![idle()]);
        assert!(flyout.grown.words, "the panel never shrinks under the pointer");
    }

    #[test]
    fn an_overlay_s_words_grow_the_cards_and_toolbar_buttons_add_their_row() {
        let worded = WindowCard { description: Some("3 unread messages".to_owned()), buttons: Vec::new() };
        let with = |card: WindowCard| FlyoutRow::Window {
            id: 1,
            own_icon: None,
            icon: None,
            initial: 'A',
            title: "a".to_owned(),
            active: false,
            hung: false,
            closable: true,
            badge: SlotBadge::default(),
            card,
        };
        assert_eq!(card_rows(&[window(SlotBadge::default(), false)]), CardRows::default());
        assert_eq!(card_rows(&[with(worded)]), CardRows { words: true, toolbar: false });
        let button = ThumbButtonShown { id: 1, picture: None, tip: None, disabled: false, plate: true, interactive: true, dismiss: false };
        let tooled = WindowCard { description: None, buttons: vec![button] };
        assert_eq!(card_rows(&[with(tooled), app(SlotBadge::default(), false)]), CardRows { words: false, toolbar: true });
    }

    #[test]
    fn a_hung_row_s_overlay_is_half_seen_and_a_row_without_one_draws_none() {
        let dotted = SlotBadge { overlay: Some(OVERLAY), progress: None, call: None };
        assert_eq!(row_overlay(Some(&window(dotted, false))), Some((OVERLAY, 1.0)));
        assert_eq!(row_overlay(Some(&window(dotted, true))), Some((OVERLAY, 0.5)));
        assert_eq!(row_overlay(Some(&app(dotted, true))), Some((OVERLAY, 0.5)));
        assert_eq!(row_overlay(Some(&app(dotted, false))), Some((OVERLAY, 1.0)));
        assert_eq!(row_overlay(Some(&window(SlotBadge::default(), true))), None);
        assert_eq!(row_overlay(Some(&FlyoutRow::NewWindow { slot: 1 })), None);
    }

    #[test]
    fn a_grown_title_row_puts_the_title_at_4_to_24_and_the_words_at_24_to_40() {
        let title_box = rect(40.0, 136.0, 216.0, 180.0);
        assert_eq!(title_line(title_box, false), title_box);
        assert_eq!(title_line(title_box, true), rect(40.0, 140.0, 216.0, 160.0));
        assert_eq!(words_line(title_box), rect(40.0, 160.0, 216.0, 176.0));
        assert_eq!(card_progress(SlotBadge { overlay: None, progress: Some(PROGRESS), call: None }, true), Some(PROGRESS));
        assert_eq!(card_progress(SlotBadge { overlay: None, progress: Some(PROGRESS), call: None }, false), None, "no words in a short row");
    }

    #[test]
    fn a_row_s_words_end_at_its_end_and_the_title_stops_8_before_them() {
        let head = rect(8.0, 8.0, 272.0, 44.0);
        let (words, title_end) = row_words_box(head, 264.0, 30.0);
        assert_eq!(words, rect(234.0, 8.0, 264.0, 44.0));
        assert_eq!(title_end, 226.0);
    }

    #[test]
    fn a_row_s_overlay_is_12_on_a_16_icon_and_16_on_a_24() {
        let scale = DpiScale::from_dots_per_inch(96);
        let head = rect(8.0, 8.0, 272.0, 44.0);
        let small = row_overlay_corner(head, 16.0, scale);
        assert_eq!(small, rect(24.0, 24.0, 36.0, 36.0), "4 past the 16 icon's end, 2 below it");
        let large = row_overlay_corner(head, 24.0, scale);
        assert_eq!(large, rect(28.0, 22.0, 44.0, 38.0), "1 clear of the lane under the 24 icon");
    }

    #[test]
    fn a_list_row_holds_its_call_s_plate_glowing_from_its_bottom() {
        let palette = Palette::CORRIDOR;
        let calling = |kind| SlotBadge { call: Some(CallShown { kind, breath: None }), ..SlotBadge::default() };
        let plate = row_call_plate(Some(&window(calling(CallKind::Error), false)), &palette, false).expect("a plate");
        assert_eq!(plate, call_plate(CallKind::Error, &palette, false, crate::config::DockEdge::Bottom));
        assert!(matches!(plate.fill, Fill::VerticalGradient { top, bottom } if bottom.alpha > top.alpha), "strong at the bottom");
        let framed = row_call_plate(Some(&app(calling(CallKind::Paused), false)), &palette, true).expect("a plate");
        assert_eq!(framed.frame, Some(palette.status_paused.with_alpha(0.70)), "console frames it");
        let attention = row_call_plate(Some(&app(calling(CallKind::Attention), false)), &palette, false);
        assert_eq!(attention.map(|plate| plate.fill), Some(Fill::Solid(palette.accent_open)));
        assert_eq!(row_call_plate(Some(&window(SlotBadge::default(), false)), &palette, false), None);
        assert_eq!(row_call_plate(Some(&FlyoutRow::NewWindow { slot: 1 }), &palette, false), None);
    }
}
