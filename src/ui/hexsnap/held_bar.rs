//! A held area's bar, laid out and drawn on the overlay in the place of
//! Hexsnap's bar: a video's pre-record bar with its countdown menu and the
//! note it makes of the area on a plate of its own under the keys, or a
//! still's bar of one button, the area's size, the magnet and Close. Both sit centred
//! at the top of the work area, and their hint is the area's keys. A
//! pre-record bar too wide for its screen gives toggles up to its "..."
//! menu.

// -- Crate Imports --
use super::capture_overlay::{BAR_MARGIN, BAR_TOP_GAP, CapturePainter};
use super::held_photo_bar::{HeldPhotoWords, bar_room, held_photo_parts};
use super::pre_record_bar::{
    COUNTDOWN_PART, HeldFacts, MORE_PART, PreRecordWords, fitted_parts, more_item_control, shown_control, whole_control,
};
use crate::locale::Catalog;
use crate::render::{Error as RenderError, LogicalRect, RenderContext, TextStyle};
use crate::screen_tools::{SnapKind, SnapMode, SnapTool};
use crate::ui::copy::{HINT_ALL_KEYS, ctrl_hint_words};
use crate::ui::instruments::bar_menu::{MENU_PART, bar_menu_width, draw_bar_menu, place_bar_menu, widen_bar_menu};
use crate::ui::instruments::bar_state::{BarControl, BarPlaced};
use crate::ui::instruments::hint_items::{HintFor, hint_items};
use crate::ui::instruments::hint_list::{BarHint, HintItem, draw_note, place_note};
use crate::ui::instruments::instrument_bar::{InstrumentBar, bar_width, draw_bar, place_bar};

/// The keys under a held area's bar, without Ctrl's where the area does not
/// snap: only a Region area is pulled, so a video held from Window or Screen
/// lists no Ctrl item, in either of its modes' words.
fn held_items<'c>(tool: &SnapTool, control: bool, catalog: &'c Catalog) -> Vec<HintItem<'c>> {
    let mut items = hint_items(HintFor::Snap { stage: tool.stage(), snapping: tool.snapping(), control }, catalog);
    if tool.mode() != SnapMode::Region {
        let ctrl = [(true, false), (true, true), (false, false), (false, true)]
            .map(|(snapping, control)| catalog.text(ctrl_hint_words(snapping, control)));
        items.retain(|item| !ctrl.contains(&item.label));
    }
    items
}

/// Where a pre-record bar `width` across is centred in `work_area`: the work
/// area itself, or, where even the bar with every toggle in its menu is too
/// wide, a lane from the left margin, so Record stays on the screen.
fn bar_lane(work_area: LogicalRect, width: f32) -> LogicalRect {
    if width <= work_area.width() - BAR_MARGIN * 2.0 {
        return work_area;
    }
    let left = work_area.left + BAR_MARGIN;
    LogicalRect { left, right: left + width, ..work_area }
}

impl<'a> CapturePainter<'a> {
    /// What the held area's bar notes about it.
    fn held_facts(&self) -> HeldFacts<'a> {
        self.screen.held.unwrap_or(HeldFacts { size: (0, 0), note: None, record_off: true })
    }

    /// The hint under the held area's bar: its keys.
    fn held_hint<'h>(&'h self, items: &'h [HintItem<'h>]) -> BarHint<'h> {
        BarHint::Keys { items, link: self.bar.link_words(self.catalog.text(HINT_ALL_KEYS)) }
    }

    /// Run `body` with the pre-record bar as the held area stands and its
    /// screen's room takes it, its words and how many toggles left it.
    fn with_pre_record_bar<Answer>(
        &self,
        context: &mut RenderContext<'_>,
        body: impl FnOnce(&mut RenderContext<'_>, &InstrumentBar<'_>, &PreRecordWords<'_>, usize) -> Answer,
    ) -> Answer {
        let (tool, facts) = (self.screen.tool, self.held_facts());
        let words = PreRecordWords::new(tool, facts.size, self.screen.control, self.catalog);
        let (parts, hidden) = fitted_parts(context, (tool, &words), (facts.record_off, self.bar_room_width(context)));
        let items = held_items(tool, self.screen.control, self.catalog);
        let shown = |control: Option<BarControl>| control.and_then(|control| shown_control(control, hidden));
        let (hovered, pressed) = (shown(self.bar.hovered), shown(self.bar.pressed));
        let bar = InstrumentBar { parts: &parts, hint: self.held_hint(&items), hovered, pressed };
        body(context, &bar, &words, hidden)
    }

    /// Run `body` with the still's bar as the held area stands.
    fn with_photo_bar<Answer>(
        &self,
        context: &mut RenderContext<'_>,
        body: impl FnOnce(&mut RenderContext<'_>, &InstrumentBar<'_>) -> Answer,
    ) -> Answer {
        let (tool, facts) = (self.screen.tool, self.held_facts());
        let words = HeldPhotoWords::new(tool, facts.size, self.screen.control, self.catalog);
        let parts = held_photo_parts(&words);
        let items = held_items(tool, self.screen.control, self.catalog);
        let bar = InstrumentBar { parts: &parts, hint: self.held_hint(&items), hovered: self.bar.hovered, pressed: self.bar.pressed };
        body(context, &bar)
    }

    /// Lay the held area's bar out in `work_area`, `held` being the area on
    /// this screen: a still's at the top, or at the bottom where the area is
    /// at the top; a video's with the area's
    /// note on its own plate under the keys, its countdown menu under its
    /// button while open, and the "..." menu, as wide as its words, under
    /// the button that stands for the toggles a narrow screen left out. Its
    /// controls answer as the whole bar's.
    pub(super) fn place_held_bar(&self, context: &mut RenderContext<'_>, work_area: LogicalRect, held: Option<LogicalRect>) -> BarPlaced {
        let (tool, note) = (self.screen.tool, self.held_facts().note);
        if tool.kind() == SnapKind::Photo {
            return self.with_photo_bar(context, |context, bar| {
                let room = bar_room(work_area, bar_width(context, bar.parts), BAR_TOP_GAP, held);
                place_bar(context, bar, room, BAR_TOP_GAP)
            });
        }
        self.with_pre_record_bar(context, |context, bar, words, hidden| {
            let mut placed = place_bar(context, bar, bar_lane(work_area, bar_width(context, bar.parts)), BAR_TOP_GAP);
            let measure = |text: &str, style| context.measure_text(text, style).width;
            if let Some(note) = note {
                place_note(&measure, &mut placed, note);
            }
            placed.renumber(|control| whole_control(control, hidden));
            if tool.menu_open() {
                place_bar_menu(&mut placed, BarControl { part: COUNTDOWN_PART, option: 0 }, words.menu_length());
            }
            if tool.more_open() && hidden > 0 {
                let items = words.more_items(tool, hidden);
                place_bar_menu(&mut placed, BarControl { part: MORE_PART, option: 0 }, items.len());
                let width = bar_menu_width(&|text| measure(text, TextStyle::Body), &items);
                widen_bar_menu(&mut placed, width, (work_area.left + BAR_MARGIN, work_area.right - BAR_MARGIN));
                let item = |control: BarControl| more_item_control(control.option, hidden);
                placed.renumber(|control| if control.part == MENU_PART { item(control) } else { control });
            }
            placed
        })
    }

    /// Draw the held area's bar where `placed` says.
    pub(super) fn paint_held_bar(&self, context: &mut RenderContext<'_>, placed: &BarPlaced) -> Result<(), RenderError> {
        let (palette, style, hovered, tool) = (self.palette, self.style, self.bar.hovered, self.screen.tool);
        if tool.kind() == SnapKind::Photo {
            return self.with_photo_bar(context, |context, bar| draw_bar(context, (palette, style), bar, placed));
        }
        let note = self.held_facts().note;
        self.with_pre_record_bar(context, |context, bar, words, hidden| {
            draw_bar(context, (palette, style), bar, placed)?;
            note.map_or(Ok(()), |note| draw_note(context, (palette, style), placed, note))?;
            let items = if tool.more_open() { words.more_items(tool, hidden) } else { words.menu_items(tool) };
            draw_bar_menu(context, (palette, style), placed, (&items, hovered))
        })
    }
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::{bar_lane, held_items};
    use crate::locale::Catalog;
    use crate::render::LogicalRect;
    use crate::ui::instruments::placement::centred_at_top;
    use crate::screen_tools::{
        Desk, Frame, FrameSet, Held, HitWindow, Intent, SnapKind, SnapMode, SnapOffer, SnapTool, VirtualPoint, VirtualRect,
    };

    /// A tool of `kind` and `mode` holding an area on a 200 x 200 screen with
    /// one window on it.
    fn holding(kind: SnapKind, mode: SnapMode) -> SnapTool {
        let frames = FrameSet::new(vec![Frame::new(VirtualPoint { x: 0, y: 0 }, 200, 200, 96, vec![40u8; 200 * 200 * 4]).expect("a frame")]);
        let windows = [HitWindow::new(1, VirtualRect { left: 10, top: 10, right: 150, bottom: 150 }, &[], true)];
        let desk = Desk { frames: &frames, windows: &windows, boxes: &[] };
        let mut tool = SnapTool::new(kind, mode, SnapOffer { screens: 1, text: true, video: true }, 0);
        let (from, to) = (VirtualPoint { x: 20, y: 20 }, VirtualPoint { x: 100, y: 100 });
        match mode {
            SnapMode::Region | SnapMode::Text => {
                tool.on_intent(Intent::DragStarted { from, to }, Held::default(), desk);
                tool.on_intent(Intent::DragEnded { from, to }, Held::default(), desk);
            }
            _ => {
                tool.on_intent(Intent::Aim { at: from }, Held::default(), desk);
                tool.on_intent(Intent::Click { at: from, shift: false }, Held::default(), desk);
            }
        }
        assert!(tool.held(), "{kind:?} {mode:?}");
        tool
    }

    #[test]
    fn ctrl_is_listed_only_where_the_held_area_snaps() {
        let english = Catalog::english();
        let skips = |tool: &SnapTool, control| {
            let items = held_items(tool, control, english);
            items.iter().any(|item| item.label == "Hold to skip snap" || item.label == "Snapping is off while held")
        };
        assert!(skips(&holding(SnapKind::Video, SnapMode::Region), false));
        assert!(skips(&holding(SnapKind::Video, SnapMode::Region), true), "the held word too");
        assert!(skips(&holding(SnapKind::Photo, SnapMode::Region), false));
        assert!(!skips(&holding(SnapKind::Video, SnapMode::Window), false), "a window's frame is not pulled");
        assert!(!skips(&holding(SnapKind::Video, SnapMode::Screen), true));
        assert!(!skips(&holding(SnapKind::Photo, SnapMode::Text), false));
    }

    #[test]
    fn with_snapping_remembered_off_the_ctrl_item_reads_hold_to_snap_where_the_area_snaps_and_is_absent_elsewhere() {
        let english = Catalog::english();
        let words = |tool: &SnapTool, control| {
            let items = held_items(tool, control, english);
            items.iter().map(|item| item.label.to_owned()).find(|label| label.contains("snap") || label.contains("Snap"))
        };
        let region = holding(SnapKind::Photo, SnapMode::Region).with_snapping(false);
        assert_eq!(words(&region, false).as_deref(), Some("Hold to snap"));
        assert_eq!(words(&region, true).as_deref(), Some("Snapping is on while held"));
        let window = holding(SnapKind::Video, SnapMode::Window).with_snapping(false);
        assert_eq!(words(&window, false), None, "a window's frame is not pulled, whatever is remembered");
        assert_eq!(words(&window, true), None);
    }

    #[test]
    fn a_pre_record_bar_too_wide_even_folded_starts_at_the_left_margin_and_one_that_fits_is_centred() {
        let work = LogicalRect { left: 100.0, top: 0.0, right: 700.0, bottom: 400.0 };
        assert_eq!(centred_at_top(bar_lane(work, 500.0), 500.0, 16.0).x, 150.0, "centred");
        assert_eq!(centred_at_top(bar_lane(work, 568.0), 568.0, 16.0).x, 116.0, "just fits: centred on the margins");
        assert_eq!(centred_at_top(bar_lane(work, 640.0), 640.0, 16.0).x, 116.0, "too wide: from the left margin, Record on the screen");
    }
}
