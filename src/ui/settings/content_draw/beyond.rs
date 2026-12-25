//! What the focus reaches past the viewport's edges. Only what is in view is
//! drawn, and Tab goes by what was drawn, so the nearest stop above the
//! viewport and the nearest below are drawn too, clipped away, with those on
//! either side of the pinned scope band; and when the focus itself was
//! scrolled out of view, its block with the stops around it. Each is drawn
//! once and remembered until the page changes.

// -- Std Imports --
use std::collections::BTreeMap;

// -- Crate Imports --
use crate::render::theme::Palette;
use crate::render::{Error as RenderError, LogicalRect, RenderContext};
use super::shifted;
use crate::ui::settings::SettingsView;
use crate::ui::settings::focus::in_content;
use crate::ui::settings::layout::Block;
use crate::ui::settings::target::Target;

/// What the frames so far learnt of the content out of view.
#[derive(Debug, Default)]
pub(in crate::ui) struct Beyond {
    /// What answers in each block looked at, by the block's place, as if the
    /// content were not scrolled.
    known: Known,
    /// The block the focus was last drawn in, and how many there were.
    pub(in crate::ui) focus_block: Option<(usize, usize)>,
    /// The focus the last frame was drawn with.
    focus: Option<Target>,
    /// The scroll the last frame was drawn at.
    pub(in crate::ui) drawn_scroll: f32,
    /// How many blocks out of view were drawn.
    #[cfg(test)]
    drawn: usize,
}

type Known = BTreeMap<usize, Vec<(LogicalRect, Target)>>;

impl Beyond {
    /// The page changed.
    pub(in crate::ui) fn forget(&mut self) {
        self.known.clear();
    }

    /// The focus moved or a control was used, which may change what answers in
    /// a block; one where nothing does stays so until the page changes.
    pub(in crate::ui) fn forget_answers(&mut self) {
        self.known.retain(|_, hits| hits.is_empty());
    }
}

/// Whether `block` can hold a stop of its own.
fn holds_stops(block: &Block) -> bool {
    !matches!(block, Block::Card { .. } | Block::Well { .. } | Block::Scope { .. })
}

/// Draws blocks out of view, one time each.
struct Reaching<'a, 'c, 'd> {
    context: &'a mut RenderContext<'c>,
    palette: &'d Palette,
    blocks: &'d [Block],
    by: f32,
    known: Known,
}

impl Reaching<'_, '_, '_> {
    /// What answers in the block at `index`.
    fn draw(&mut self, view: &mut SettingsView, index: usize) -> Result<&[(LogicalRect, Target)], RenderError> {
        if !self.known.contains_key(&index) {
            let held = std::mem::take(&mut view.hits);
            let drawn = view.draw_block(self.context, self.palette, &self.blocks[index], self.by);
            let hits = std::mem::replace(&mut view.hits, held);
            self.known.insert(index, hits.into_iter().map(|(bounds, target)| (shifted(bounds, -self.by), target)).collect());
            #[cfg(test)]
            {
                view.beyond.drawn += 1;
            }
            drawn?;
        }
        Ok(&self.known[&index])
    }

    /// Draw the blocks of `run` up to the first with a stop.
    fn reach<'i>(&mut self, view: &mut SettingsView, run: impl Iterator<Item = &'i usize>) -> Result<(), RenderError> {
        for &index in run {
            let hits = self.draw(view, index)?.to_vec();
            if hits.iter().any(|(_, target)| view.is_focus_stop(*target)) {
                break;
            }
        }
        Ok(())
    }

    /// Draw the blocks of `runs` up to the nearest stop on each side of the
    /// block at `place`.
    fn reach_around(&mut self, view: &mut SettingsView, runs: [&[usize]; 2], place: usize) -> Result<(), RenderError> {
        for run in runs {
            self.reach(view, run.iter().rev().filter(|&&index| index < place))?;
            self.reach(view, run.iter().filter(|&&index| index > place))?;
        }
        Ok(())
    }

    /// The first of `run` that holds `focus`.
    fn find(&mut self, view: &mut SettingsView, run: impl Iterator<Item = usize>, focus: Target) -> Result<Option<usize>, RenderError> {
        for index in run {
            if self.draw(view, index)?.iter().any(|(_, target)| view.same_stop(*target, focus)) {
                return Ok(Some(index));
            }
        }
        Ok(None)
    }
}

/// Whether some of `block`, moved down by `by`, shows in `viewport`.
pub(super) fn on_screen(block: &Block, viewport: LogicalRect, by: f32) -> bool {
    let bounds = block.bounds();
    bounds.bottom + by >= viewport.top && bounds.top + by <= viewport.bottom
}

impl SettingsView {
    /// Draw the blocks out of view the focus can go to next, for what answers
    /// in them alone.
    pub(super) fn draw_beyond(
        &mut self,
        context: &mut RenderContext<'_>,
        palette: &Palette,
        blocks: &[Block],
        by: f32,
    ) -> Result<(), RenderError> {
        self.beyond.drawn_scroll = self.scroll;
        if self.beyond.focus != self.focus {
            self.beyond.focus = self.focus;
            self.beyond.forget_answers();
        }
        let known = std::mem::take(&mut self.beyond.known);
        let mut reaching = Reaching { context, palette, blocks, by, known };
        // The caret is drawn over the clip: a field out of view shows none.
        let caret = self.caret.take();
        let reached = self.reach_stops(&mut reaching);
        self.caret = caret;
        self.beyond.known = reaching.known;
        reached
    }

    fn reach_stops(&mut self, reaching: &mut Reaching<'_, '_, '_>) -> Result<(), RenderError> {
        let (viewport, blocks, by) = (self.regions().viewport, reaching.blocks, reaching.by);
        let out = blocks.iter().enumerate().filter(|(_, block)| holds_stops(block) && !on_screen(block, viewport, by));
        let (above, below): (Vec<usize>, Vec<usize>) =
            out.map(|(index, _)| index).partition(|&index| blocks[index].bounds().bottom + by < viewport.top);
        reaching.reach(self, above.iter().rev())?;
        reaching.reach(self, below.iter())?;
        // The band may be pinned far from where the page has it.
        if let Some(band) = blocks.iter().position(|block| matches!(block, Block::Scope { .. })) {
            reaching.reach_around(self, [&above, &below], band)?;
        }
        let Some(focus) = self.focus.filter(|focus| in_content(*focus)) else {
            return Ok(());
        };
        let Some((last, count)) = self.beyond.focus_block.take() else {
            return Ok(());
        };
        let same = count == blocks.len();
        if same && on_screen(&blocks[last], viewport, by) {
            return Ok(());
        }
        // Where it was, else wherever the page now has it.
        let everywhere = above.iter().chain(&below).copied();
        let Some(found) = reaching.find(self, same.then_some(last).into_iter().chain(everywhere), focus)? else {
            return Ok(());
        };
        reaching.reach_around(self, [&above, &below], found)
    }

    /// Put what answers in the block at `index`, out of view, among the hits,
    /// or that it is not known.
    pub(super) fn place_beyond(&mut self, index: usize, block: &Block, by: f32) {
        match self.beyond.known.get(&index) {
            Some(hits) => self.hits.extend(hits.iter().map(|(bounds, target)| (shifted(*bounds, by), *target))),
            None if holds_stops(block) => self.hits.push((shifted(block.bounds(), by), Target::Unseen)),
            None => {}
        }
    }

    /// Remember that the block at `index` of `count` holds the focus, when one
    /// of the hits from `first` on does.
    pub(super) fn note_focus(&mut self, index: usize, first: usize, count: usize) {
        if self.hits[first..].iter().any(|(_, target)| self.focus.is_some_and(|focus| self.same_stop(*target, focus))) {
            self.beyond.focus_block = Some((index, count));
        }
    }
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use std::time::Instant;

    use super::*;
    use crate::config::{BarStyle, reload_config_file};
    use crate::locale::Catalog;
    use crate::render::{LogicalSize, RenderDevice, LayerPainter};
    use crate::ui::settings::model::ImportPreview;
    use crate::ui::settings::pages::Page;
    use crate::ui::settings::rows::RowId;
    use crate::ui::settings::test_model::{model, model_on_screens, model_with};
    use crate::ui::settings::{SettingsModel, SettingsPainter};
    use crate::ui::start::{StartKey, StartKeyEvent, StartModifiers};

    const SIZE: LogicalSize = LogicalSize { width: 960.0, height: 680.0 };

    struct Desk {
        device: RenderDevice,
        view: SettingsView,
    }

    impl Desk {
        fn new(model: SettingsModel, page: Page, size: LogicalSize) -> Desk {
            let mut view = SettingsView::new(model, BarStyle::Premium, Catalog::english());
            view.size = size;
            view.go_to(page);
            let mut desk = Desk { device: RenderDevice::new().expect("a render device"), view };
            desk.draw();
            desk
        }

        fn draw(&mut self) {
            let view = &mut self.view;
            let painted = self.device.draw_pixels(960, 96, |context| SettingsPainter { view, palette: &Palette::CORRIDOR }.paint_base(context));
            painted.expect("drawn");
        }

        /// Tab, then what a frame shows of it.
        fn tab(&mut self, forward: bool) -> Option<Target> {
            self.view.move_focus(forward);
            self.draw();
            self.assert_in_view();
            self.view.focus
        }

        fn assert_in_view(&self) {
            let place = self.view.hits.iter().find(|(_, target)| Some(*target) == self.view.focus);
            if let Some((bounds, target)) = place.filter(|(_, target)| in_content(*target)) {
                assert_eq!(self.view.distance_from_view(*bounds), 0.0, "{target:?} is scrolled into view");
            }
        }

        /// The content's stops, in order.
        fn stops(&self) -> Vec<Target> {
            let hits = self.view.hits.iter().map(|(_, target)| *target);
            hits.filter(|target| in_content(*target) && self.view.is_focus_stop(*target)).collect()
        }
    }

    fn held_tab(shift: bool) -> StartKeyEvent {
        StartKeyEvent::Pressed { key: StartKey::Tab, modifiers: StartModifiers { shift, ..Default::default() }, repeat: true }
    }

    fn preview(count: usize) -> SettingsModel {
        let lines = (0..count).map(|at| format!("Line {at}").into()).collect();
        SettingsModel { import_preview: Some(ImportPreview { lines, can_import: true, ..ImportPreview::default() }), ..model() }
    }

    #[test]
    fn tab_from_import_goes_to_the_preview_s_own_button_wherever_the_page_stands() {
        let (import, confirm) = (Target::Button(RowId::ImportSetup), Target::Button(RowId::ImportConfirm));
        for lines in [1, 9, 200] {
            for scrolled in [0.0, 80.0, 250.0, 700.0, 4000.0] {
                let mut desk = Desk::new(model(), Page::Setup, SIZE);
                desk.view.focus = Some(import);
                desk.view.pending_row = Some(RowId::ImportSetup);
                desk.draw();
                desk.view.set_model(preview(lines));
                desk.draw();
                desk.view.scroll = (desk.view.scroll + scrolled).min(desk.view.scroll_limit());
                desk.draw();
                assert_eq!(desk.tab(true), Some(confirm), "{lines} lines, {scrolled} further");
                assert_eq!(desk.tab(false), Some(import));
            }
        }
    }

    #[test]
    fn a_preview_left_from_before_and_one_just_read_take_the_same_tab() {
        let locks = b"[look]\nform = dock\n[start]\nhotkey = none\n[quick_ring]\nhotkey = ctrl+e\nshape = signposts\n";
        let page = |shown: SettingsModel| {
            let locked = model_with(&reload_config_file(Some(locks)).expect("the file reads"));
            SettingsModel { import_preview: shown.import_preview, ..locked }
        };
        // The page scrolls further to "Import..." when the preview is already
        // under it.
        for before in [model(), preview(9)] {
            let mut desk = Desk::new(page(before), Page::Setup, SIZE);
            desk.view.focus = Some(Target::Button(RowId::ImportSetup));
            desk.view.pending_row = Some(RowId::ImportSetup);
            desk.draw();
            desk.view.set_model(page(preview(9)));
            desk.draw();
            assert_eq!(desk.tab(true), Some(Target::Button(RowId::ImportConfirm)));
        }
    }

    /// Every page on one screen and on two, with all its stops in order.
    fn pages() -> impl Iterator<Item = (SettingsModel, Page, Vec<Target>)> {
        let models = [model(), model_on_screens(&Default::default(), 2)];
        models.into_iter().flat_map(|model| {
            Page::ALL.into_iter().filter_map(move |page| {
                let whole = Desk::new(model.clone(), page, LogicalSize { width: 960.0, height: 40_000.0 }).stops();
                (!whole.is_empty()).then(|| (model.clone(), page, whole))
            })
        })
    }

    #[test]
    fn tab_walks_every_stop_of_every_page_there_and_back() {
        for (model, page, whole) in pages() {
            let mut desk = Desk::new(model, page, SIZE);
            while desk.tab(true) != Some(whole[0]) {}
            for stop in &whole[1..] {
                assert_eq!(desk.tab(true), Some(*stop), "{page:?}");
            }
            for stop in whole.iter().rev().skip(1) {
                assert_eq!(desk.tab(false), Some(*stop), "{page:?}, back");
            }
            assert!(desk.tab(false).is_some_and(|target| !in_content(target)), "{page:?}: then the window's own");
        }
    }

    #[test]
    fn a_held_tab_that_outruns_the_frames_skips_no_stop_and_leaves_only_at_the_end() {
        for (model, page, whole) in pages() {
            for forward in [true, false] {
                let mut desk = Desk::new(model.clone(), page, SIZE);
                let order: Vec<Target> = if forward { whole.clone() } else { whole.iter().rev().copied().collect() };
                while desk.tab(true) != Some(whole[0]) {}
                while desk.view.focus != Some(order[0]) {
                    desk.tab(true);
                }
                let mut walked = vec![order[0]];
                for press in 1..order.len() * 8 + 8 {
                    desk.view.on_key(held_tab(!forward), Instant::now());
                    if press % 7 == 0 {
                        desk.draw();
                        desk.assert_in_view();
                    }
                    let focus = desk.view.focus.expect("a focus");
                    if !in_content(focus) {
                        break;
                    }
                    if walked.last() != Some(&focus) {
                        walked.push(focus);
                    }
                }
                assert_eq!(walked, order, "{page:?}, forward {forward}");
                assert!(!desk.view.focus.is_some_and(in_content), "{page:?} is left at last");
            }
        }
    }

    #[test]
    fn tab_into_a_page_with_no_stop_in_view_takes_the_nearest() {
        let nearest = |down: f32, forward: bool| {
            let mut desk = Desk::new(preview(200), Page::Setup, SIZE);
            let lines = desk.view.layout.row(RowId::ImportLines).expect("the preview").bounds;
            let top = lines.top + (lines.height() - desk.view.regions().viewport.height()) * down;
            desk.view.scroll = top.round();
            desk.view.focus = forward.then_some(Target::Nav(Page::Setup));
            desk.draw();
            assert!(desk.view.hits.iter().all(|(bounds, target)| !desk.view.is_focus_stop(*target) || !in_content(*target) || desk.view.distance_from_view(*bounds) > 0.0));
            desk.tab(forward)
        };
        for forward in [true, false] {
            assert_eq!(nearest(0.2, forward), Some(Target::Button(RowId::ImportSetup)));
            assert_eq!(nearest(0.8, forward), Some(Target::Button(RowId::ImportConfirm)));
        }
    }

    #[test]
    fn the_pinned_band_s_neighbours_are_those_of_its_place_in_the_page() {
        let mut desk = Desk::new(model_on_screens(&Default::default(), 2), Page::Screens, LogicalSize { width: 960.0, height: 40_000.0 });
        let whole = desk.stops();
        let band = whole.iter().position(|target| *target == Target::ScopeChange).expect("a band");
        // Short enough that rows of the band's screen go out of view above it
        // while it stays pinned.
        desk.view.size = LogicalSize { height: 400.0, ..SIZE };
        let mut hidden = 0;
        for (forward, wanted) in [(false, whole[band - 1]), (true, whole[band + 1])] {
            for scroll in (0..desk.view.layout.height as usize).step_by(60) {
                // Nothing learnt at the last scroll helps.
                desk.view.beyond = Beyond::default();
                desk.view.focus = Some(Target::ScopeChange);
                desk.view.scroll = scroll as f32;
                desk.draw();
                let shows = desk.view.hits.iter().any(|(bounds, target)| *target == Target::ScopeChange && desk.view.distance_from_view(*bounds) == 0.0);
                if shows {
                    let after = desk.view.hits.iter().skip_while(|(_, target)| *target != Target::ScopeChange).skip(1);
                    let above = |bounds: &LogicalRect| bounds.bottom <= desk.view.regions().viewport.top;
                    hidden += after.filter(|(bounds, target)| above(bounds) && desk.view.is_focus_stop(*target)).count();
                    assert_eq!(desk.tab(forward), Some(wanted), "scrolled {scroll}");
                }
            }
        }
        assert!(hidden > 0, "the page is long enough to tell");
    }

    #[test]
    fn a_focus_on_a_screen_since_unplugged_still_leaves_the_map() {
        for forward in [false, true] {
            let mut desk = Desk::new(model_on_screens(&Default::default(), 2), Page::Screens, LogicalSize { height: 400.0, ..SIZE });
            desk.view.selected = Some(desk.view.model.screens[1].device_name.clone());
            desk.view.focus = Some(Target::MapScreen(1));
            desk.draw();
            desk.view.scroll = desk.view.scroll_limit();
            desk.draw();
            for _ in 0..2 {
                desk.view.set_model(model_on_screens(&Default::default(), 1));
                desk.draw();
            }
            assert!(desk.view.scroll > 0.0, "the map is scrolled away");
            let left = desk.tab(forward);
            assert!(left.is_some_and(|target| !matches!(target, Target::MapScreen(_))), "forward {forward}: {left:?}");
        }
    }

    #[test]
    fn a_frame_like_the_last_draws_nothing_more_out_of_view() {
        let mut fixed = Desk::new(model(), Page::Keyboard, SIZE);
        fixed.view.scroll = 300.0;
        let mut searched = Desk::new(model(), Page::Keyboard, SIZE);
        searched.view.model.shortcuts.view.query = "esc".to_owned();
        for desk in [&mut fixed, &mut searched, &mut Desk::new(model(), Page::Colours, SIZE)] {
            desk.draw();
            let drawn = desk.view.beyond.drawn;
            for _ in 0..5 {
                desk.draw();
            }
            assert_eq!(desk.view.beyond.drawn, drawn);
            // A scroll asks for the next block or two, not the rest.
            desk.view.scroll = (desk.view.scroll + 40.0).min(desk.view.scroll_limit());
            desk.draw();
            assert!(desk.view.beyond.drawn <= drawn + 12, "{} more", desk.view.beyond.drawn - drawn);
        }
    }

    #[test]
    fn tab_into_a_scrolled_page_takes_what_is_in_view() {
        let mut desk = Desk::new(model(), Page::Setup, SIZE);
        desk.view.scroll = desk.view.scroll_limit();
        desk.draw();
        let scroll = desk.view.scroll;
        assert!(scroll > 0.0);
        while !desk.tab(true).is_some_and(in_content) {}
        assert_eq!(desk.view.scroll, scroll);
    }

    #[test]
    fn a_few_blocks_past_the_edges_are_drawn_and_not_the_page() {
        let mut desk = Desk::new(preview(200), Page::Setup, SIZE);
        let viewport = desk.view.regions().viewport;
        desk.view.focus = Some(Target::Button(RowId::ImportSetup));
        desk.view.pending_row = Some(RowId::ImportSetup);
        desk.draw();
        let below = desk.view.hits.iter().filter(|(bounds, target)| in_content(*target) && target.takes_focus() && bounds.top >= viewport.bottom);
        assert_eq!(below.count(), 1);
    }
}
