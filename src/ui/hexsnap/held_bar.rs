//! A held area's bar, laid out and drawn on the overlay in the place of
//! Hexsnap's bar: a video's pre-record bar with its countdown menu and the
//! note it makes of the area on a plate of its own under the keys, or a
//! still's bar of one button, the area's size and Close. Both sit centred
//! at the top of the work area, and their hint is the area's keys.

// -- Crate Imports --
use super::capture_overlay::{BAR_TOP_GAP, CapturePainter};
use super::held_photo_bar::{HeldPhotoWords, bar_room, held_photo_parts};
use super::pre_record_bar::{COUNTDOWN_PART, HeldFacts, PreRecordWords, pre_record_parts};
use crate::render::{Error as RenderError, LogicalRect, RenderContext};
use crate::screen_tools::SnapKind;
use crate::ui::copy::HINT_ALL_KEYS;
use crate::ui::instruments::bar_menu::{draw_bar_menu, place_bar_menu};
use crate::ui::instruments::bar_state::{BarControl, BarPlaced};
use crate::ui::instruments::hint_items::{HintFor, hint_items};
use crate::ui::instruments::hint_list::{BarHint, HintItem, draw_note, place_note};
use crate::ui::instruments::instrument_bar::{InstrumentBar, bar_width, draw_bar, place_bar};

impl<'a> CapturePainter<'a> {
    /// What the held area's bar notes about it.
    fn held_facts(&self) -> HeldFacts<'a> {
        self.screen.held.unwrap_or(HeldFacts { size: (0, 0), note: None, record_off: true })
    }

    /// The hint under the held area's bar: its keys.
    fn held_hint<'h>(&'h self, items: &'h [HintItem<'h>]) -> BarHint<'h> {
        BarHint::Keys { items, link: self.bar.link_words(self.catalog.text(HINT_ALL_KEYS)) }
    }

    /// Run `body` with the pre-record bar as the held area stands, its
    /// words and the countdown menu's.
    fn with_pre_record_bar<Answer>(
        &self,
        context: &mut RenderContext<'_>,
        body: impl FnOnce(&mut RenderContext<'_>, &InstrumentBar<'_>, &PreRecordWords<'_>) -> Answer,
    ) -> Answer {
        let (tool, facts) = (self.screen.tool, self.held_facts());
        let words = PreRecordWords::new(tool, facts.size, self.catalog);
        let parts = pre_record_parts(tool, &words, facts.record_off);
        let items = hint_items(HintFor::Snap { stage: tool.stage(), control: false }, self.catalog);
        let bar = InstrumentBar { parts: &parts, hint: self.held_hint(&items), hovered: self.bar.hovered, pressed: self.bar.pressed };
        body(context, &bar, &words)
    }

    /// Run `body` with the still's bar as the held area stands.
    fn with_photo_bar<Answer>(
        &self,
        context: &mut RenderContext<'_>,
        body: impl FnOnce(&mut RenderContext<'_>, &InstrumentBar<'_>) -> Answer,
    ) -> Answer {
        let (tool, facts) = (self.screen.tool, self.held_facts());
        let words = HeldPhotoWords::new(tool, facts.size, self.catalog);
        let parts = held_photo_parts(&words);
        let items = hint_items(HintFor::Snap { stage: tool.stage(), control: false }, self.catalog);
        let bar = InstrumentBar { parts: &parts, hint: self.held_hint(&items), hovered: self.bar.hovered, pressed: self.bar.pressed };
        body(context, &bar)
    }

    /// Lay the held area's bar out in `work_area`, `held` being the area on
    /// this screen: a still's at the top, or at the bottom where the area is
    /// at the top; a video's with the area's
    /// note on its own plate under the keys and its countdown menu under its
    /// button while open.
    pub(super) fn place_held_bar(&self, context: &mut RenderContext<'_>, work_area: LogicalRect, held: Option<LogicalRect>) -> BarPlaced {
        if self.screen.tool.kind() == SnapKind::Photo {
            return self.with_photo_bar(context, |context, bar| {
                let room = bar_room(work_area, bar_width(context, bar.parts), BAR_TOP_GAP, held);
                place_bar(context, bar, room, BAR_TOP_GAP)
            });
        }
        let (menu_open, note) = (self.screen.tool.menu_open(), self.held_facts().note);
        self.with_pre_record_bar(context, |context, bar, words| {
            let mut placed = place_bar(context, bar, work_area, BAR_TOP_GAP);
            if let Some(note) = note {
                place_note(&|text, style| context.measure_text(text, style).width, &mut placed, note);
            }
            if menu_open {
                place_bar_menu(&mut placed, BarControl { part: COUNTDOWN_PART, option: 0 }, words.menu_length());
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
        self.with_pre_record_bar(context, |context, bar, words| {
            draw_bar(context, (palette, style), bar, placed)?;
            note.map_or(Ok(()), |note| draw_note(context, (palette, style), placed, note))?;
            draw_bar_menu(context, (palette, style), placed, (&words.menu_items(tool), hovered))
        })
    }
}
