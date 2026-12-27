//! The colour history window as a mode of the settings view: the same frame,
//! title bar, hover, press, focus and wheel, with Hexpick's body in place of
//! the rail and the page. Its title bar has no maximize and no Back: Keep on
//! top, Minimize and Close. What it shows comes from the model's
//! Hexpick facts; what a click asks goes out as an action for the
//! application, which owns the clipboard, the history and the favourites.

// -- Std Imports --
use std::time::Instant;

// -- Crate Imports --
use super::caption_mark::CaptionMark;
use super::geometry::Regions;
use super::outcome::{CaptionCommand, ColourAction, SettingsAction, SettingsOutcome};
use super::target::Target;
use super::{CaptionLayout, Page, SettingsView};
use crate::config::BarStyle;
use crate::locale::Catalog;
use crate::render::theme::Palette;
use crate::render::{
    Error as RenderError, Fill, GlyphFinish, LogicalRect, MotionScale, RenderContext, Shape, TextAlignment, TextStyle,
};
use crate::ui::ModuleLogo;
use crate::ui::glyphs::glyph_edit::PIN;
use crate::ui::hexpick::{
    HISTORY_SIZE, HistoryState, HistoryTarget, Scene, colour_in_format, draw_history_body, list_height, list_rect,
};
use crate::ui::settings::model::SettingsModel;
use crate::ui::settings_copy as copy;

impl Regions {
    /// The colour history window's regions: its title bar, and the list's
    /// clip as the viewport the wheel and the scroll thumb run over.
    pub(in crate::ui) fn history(size: crate::render::LogicalSize) -> Regions {
        let title = LogicalRect { left: 0.0, top: 0.0, right: size.width, bottom: super::geometry::TITLE_HEIGHT };
        let nothing = LogicalRect::default();
        let viewport = list_rect(size.height);
        Regions { title, rail: nothing, header: nothing, viewport, status: nothing, column_left: 0.0, column_width: 0.0 }
    }
}

impl SettingsView {
    /// The colour history window's view over `model`.
    pub fn colour_history_window(model: SettingsModel, style: BarStyle, catalog: &'static Catalog) -> SettingsView {
        let mut view = SettingsView::new(model, style, catalog);
        view.size = HISTORY_SIZE;
        view.page = Page::ColourHistory;
        view.focus = None;
        let mut state = HistoryState::default();
        state.follow(&view.model.screen_tools);
        view.history_state = Some(state);
        view
    }

    /// Whether this view is the colour history window.
    pub fn is_colour_history(&self) -> bool {
        self.page == Page::ColourHistory
    }

    /// Keep on top as the window draws it, for the application to apply.
    pub fn keeps_on_top(&self) -> bool {
        self.history_state.as_ref().is_some_and(|state| state.pinned)
    }

    /// The Shift key's state at a press, which a click on a colour reads.
    pub(super) fn note_press_shift(&mut self, shift: bool) {
        if let Some(state) = self.history_state.as_mut() {
            state.shift = shift;
        }
    }

    /// Where the caption's parts sit, for the colour history window and the
    /// converter window: Keep on top as a control, Minimize and Close; no
    /// maximize cell.
    pub(super) fn fixed_caption_layout(&self) -> CaptionLayout {
        let cells = self.regions().caption_cells();
        let controls = self
            .hits
            .iter()
            .filter(|(_, target)| {
                matches!(target, Target::History(HistoryTarget::Pin) | Target::Converter(crate::ui::converter::ConverterTarget::Pin))
            })
            .map(|(bounds, _)| *bounds)
            .collect();
        let minimize = if self.is_update_window() { LogicalRect::default() } else { cells[1] };
        CaptionLayout { height: super::geometry::TITLE_HEIGHT, buttons: [minimize, LogicalRect::default(), cells[2]], controls }
    }

    /// Draw the whole window.
    pub(super) fn draw_colour_history(&mut self, context: &mut RenderContext<'_>, palette: &Palette) -> Result<(), RenderError> {
        let regions = self.regions();
        let title = self.catalog.text(copy::HISTORY_TITLE);
        let pin = (Target::History(HistoryTarget::Pin), self.keeps_on_top());
        self.draw_fixed_title(context, palette, regions.title, (CaptionMark::Module(ModuleLogo::Hexpick), title), Some(pin))?;
        let Some(state) = self.history_state.clone() else {
            return Ok(());
        };
        let facts = &self.model.screen_tools;
        self.layout.height = list_height(facts.favourites.len(), facts.history.len(), state.asking);
        self.scroll = self.scroll.clamp(0.0, self.scroll_limit());
        let as_history = |target: Option<Target>| match target {
            Some(Target::History(history)) => Some(history),
            _ => None,
        };
        let scene = Scene {
            facts,
            state: &state,
            catalog: self.catalog,
            palette,
            style: self.style,
            hover: as_history(self.hover),
            pressed: as_history(self.pressed),
            flash: state.flash_level(Instant::now()),
            focus: as_history(self.focus),
            scroll: self.scroll,
            focus_visible: self.focus_visible,
            size: self.size,
        };
        let drawn = draw_history_body(context, &scene)?;
        self.hits.extend(drawn.hits.into_iter().map(|(bounds, target)| (bounds, Target::History(target))));
        self.draw_thumb(context, palette)
    }

    /// The title bar of a window of a fixed size: its mark, its name, Keep
    /// on top (`pin`, and whether it is on, for a window that has one),
    /// Minimize and Close.
    pub(super) fn draw_fixed_title(
        &mut self,
        context: &mut RenderContext<'_>,
        palette: &Palette,
        bounds: LogicalRect,
        (mark, name): (CaptionMark<'_>, &str),
        pin: Option<(Target, bool)>,
    ) -> Result<(), RenderError> {
        context.fill_rect(bounds, palette.surface_base)?;
        let ink = if self.active { palette.text_secondary } else { palette.text_tertiary };
        mark.draw(context, palette)?;
        let title = LogicalRect { left: 48.0, right: bounds.right / 2.0, ..bounds };
        context.draw_text(name, TextStyle::Caption, title, ink, TextAlignment::Leading)?;
        let cells = self.regions().caption_cells();
        if let Some((pin, on)) = pin {
            let hot = self.hover == Some(pin) || self.pressed == Some(pin);
            if on || hot {
                let fill = if on { palette.accent_wash } else { palette.surface_control };
                context.fill_rect(cells[0], fill)?;
            }
            let pin_ink = if on { palette.accent } else if hot { palette.text_primary } else { ink };
            let pin_box = LogicalRect { left: cells[0].left + 15.0, top: 12.0, right: cells[0].left + 31.0, bottom: 28.0 };
            context.stroke_glyph(&PIN, pin_box, pin_ink, GlyphFinish::Round)?;
            self.hits.push((cells[0], pin));
        }
        // The window with a version's notes is read and closed.
        let minimize = (!self.is_update_window()).then_some((cells[1], CaptionCommand::Minimize));
        for (cell, command) in minimize.into_iter().chain([(cells[2], CaptionCommand::Close)]) {
            self.draw_caption_button(context, palette, cell, command)?;
            self.hits.push((cell, Target::Caption(command)));
        }
        let scale = context.dpi_scale();
        let foot = LogicalRect { top: scale.snap(bounds.bottom) - scale.device_pixel(), bottom: scale.snap(bounds.bottom), ..bounds };
        context.fill_shape(&Shape::Rect(foot), Fill::Solid(self.divider_ink(palette)))
    }

    /// What activating a control of the colour history window does.
    pub(super) fn history_activate(&mut self, target: HistoryTarget) -> SettingsOutcome {
        let Some(state) = self.history_state.as_mut() else {
            return SettingsOutcome::unchanged();
        };
        let formats = crate::ui::hexpick::FORMATS;
        match target {
            HistoryTarget::Pin => {
                state.pinned = !state.pinned;
                SettingsOutcome::action(SettingsAction::Colour(ColourAction::KeepOnTop(state.pinned)))
            }
            HistoryTarget::Pick => SettingsOutcome::action(SettingsAction::Colour(ColourAction::Pick)),
            HistoryTarget::Format(index) => match (state.current, formats.get(index)) {
                (Some(colour), Some((format, _))) => {
                    let text = colour_in_format(*format, colour);
                    if self.motion_scale != MotionScale::Off {
                        state.flash = Some((index, Instant::now()));
                    }
                    SettingsOutcome::action(SettingsAction::Colour(ColourAction::Copy { text, colour }))
                }
                _ => SettingsOutcome::unchanged(),
            },
            HistoryTarget::Colour(_, colour) => {
                if std::mem::take(&mut state.shift) {
                    state.second = Some(colour);
                } else {
                    state.current = Some(colour);
                    state.flash = None;
                }
                SettingsOutcome::redraw(true)
            }
            HistoryTarget::Star(_, colour) => SettingsOutcome::action(SettingsAction::Colour(ColourAction::Star(colour))),
            HistoryTarget::Swap => {
                let (Some(current), Some(second)) = (state.current, state.second) else {
                    return SettingsOutcome::unchanged();
                };
                state.current = Some(second);
                state.second = Some(current);
                state.flash = None;
                SettingsOutcome::redraw(true)
            }
            HistoryTarget::ClearAsk => {
                state.asking = true;
                SettingsOutcome::redraw(true)
            }
            HistoryTarget::ClearNo => {
                state.asking = false;
                SettingsOutcome::redraw(true)
            }
            HistoryTarget::ClearYes => {
                state.asking = false;
                SettingsOutcome::action(SettingsAction::Colour(ColourAction::ClearHistory))
            }
        }
    }

    /// Whether a copied row's wash is held: it fades now, or faded since it
    /// was last let go, so the window owes a frame.
    pub fn history_flash_held(&self) -> bool {
        self.history_state.as_ref().is_some_and(|state| state.flash.is_some())
    }

    /// Whether a copied row's wash still fades at `now`; once it has, it is
    /// let go.
    pub fn history_flash_running(&mut self, now: Instant) -> bool {
        self.history_state.as_mut().is_some_and(|state| state.flash_settle(now))
    }

    /// Esc while Clear history asks: it does not clear.
    pub(super) fn history_escape(&mut self) -> bool {
        self.history_state.as_mut().is_some_and(|state| std::mem::take(&mut state.asking))
    }
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use crate::config::{BarStyle, HexColour};
    use crate::locale::Catalog;
    use crate::render::theme::Palette;
    use crate::render::{LayerPainter, LogicalRect, RenderDevice};
    use crate::ui::hexpick::{Group, HISTORY_SIZE, HistoryTarget, list_rect};
    use crate::ui::settings::outcome::{ColourAction, SettingsAction};
    use crate::ui::settings::target::Target;
    use crate::ui::settings::{SettingsPainter, SettingsView, test_model};
    use std::time::Instant;

    fn colour(text: &str) -> HexColour {
        HexColour::parse(text).expect("a fixture colour")
    }

    /// The window over `history` and `favourites`, in `tag`.
    fn window(tag: &str, history: &[&str], favourites: &[&str]) -> SettingsView {
        let mut model = test_model::model();
        model.screen_tools.history = history.iter().map(|text| colour(text)).collect();
        model.screen_tools.favourites = favourites.iter().map(|text| colour(text)).collect();
        let catalog = Catalog::bundled(tag).expect("a bundled catalog");
        SettingsView::colour_history_window(model, BarStyle::Premium, catalog)
    }

    fn draw(device: &RenderDevice, view: &mut SettingsView) {
        let palette = Palette::CORRIDOR;
        device
            .draw_pixels(320, 640, |context| SettingsPainter { view, palette: &palette }.paint_base(context))
            .expect("drawn");
    }

    fn history_hits(view: &SettingsView) -> Vec<(LogicalRect, HistoryTarget)> {
        view.hits
            .iter()
            .filter_map(|(bounds, target)| match target {
                Target::History(history) => Some((*bounds, *history)),
                _ => None,
            })
            .collect()
    }

    const PICKS: [&str; 12] = [
        "#F28C28", "#3CC4D8", "#15120E", "#E8E6E2", "#3D8BF2", "#7A5CC0", "#1E1E22", "#B3ADA5", "#DCDCAA", "#6A9955",
        "#CE9178", "#1E90FF",
    ];

    #[test]
    fn the_window_draws_empty_and_full_in_both_languages_with_every_control_inside_it() {
        let device = RenderDevice::new().expect("a render device");
        for tag in ["en", "fr"] {
            for (history, favourites) in [(&[][..], &[][..]), (&PICKS[..], &PICKS[..2])] {
                let mut view = window(tag, history, favourites);
                draw(&device, &mut view);
                let whole = LogicalRect { left: 0.0, top: 0.0, right: HISTORY_SIZE.width, bottom: HISTORY_SIZE.height };
                for (bounds, target) in history_hits(&view) {
                    let inside = if target.in_list() { list_rect(HISTORY_SIZE.height) } else { whole };
                    let clipped = LogicalRect {
                        left: bounds.left.max(inside.left),
                        top: bounds.top.max(inside.top),
                        right: bounds.right.min(inside.right),
                        bottom: bounds.bottom.min(inside.bottom),
                    };
                    let reachable = clipped.width() > 0.0 && clipped.height() > 0.0;
                    // A row scrolled out of the list has nothing to click; the rest lie inside.
                    assert!(reachable || target.in_list(), "{tag} {target:?} {bounds:?} lies outside the window");
                }
                let controls = history_hits(&view).len();
                assert!(controls >= if history.is_empty() { 2 } else { 15 }, "{tag}: {controls} controls");
            }
        }
    }

    #[test]
    fn clearing_asks_first_and_cancel_or_escape_clears_nothing() {
        let mut view = window("en", &PICKS, &PICKS[..2]);
        let now = Instant::now();
        let asked = view.activate(Target::History(HistoryTarget::ClearAsk), now);
        assert_eq!(asked.action, SettingsAction::None, "the question comes first");
        assert!(view.history_state.as_ref().is_some_and(|state| state.asking));
        let backed_out = view.activate(Target::History(HistoryTarget::ClearNo), now);
        assert_eq!(backed_out.action, SettingsAction::None);
        view.activate(Target::History(HistoryTarget::ClearAsk), now);
        assert!(view.history_escape(), "Esc ends the question");
        assert!(!view.history_state.as_ref().is_some_and(|state| state.asking));
        view.activate(Target::History(HistoryTarget::ClearAsk), now);
        let cleared = view.activate(Target::History(HistoryTarget::ClearYes), now);
        assert_eq!(cleared.action, SettingsAction::Colour(ColourAction::ClearHistory));
    }

    #[test]
    fn a_click_shows_a_colour_shift_sets_the_other_and_a_format_copies_the_one_shown() {
        let mut view = window("en", &PICKS, &PICKS[..2]);
        let now = Instant::now();
        let row = |text: &str| Target::History(HistoryTarget::Colour(Group::History, colour(text)));
        view.activate(row("#15120E"), now);
        let state = view.history_state.clone().expect("a history window");
        assert_eq!(state.current, Some(colour("#15120E")));
        view.note_press_shift(true);
        view.activate(row("#E8E6E2"), now);
        assert_eq!(view.history_state.as_ref().and_then(|state| state.second), Some(colour("#E8E6E2")));
        let copied = view.activate(Target::History(HistoryTarget::Format(1)), now);
        assert_eq!(
            copied.action,
            SettingsAction::Colour(ColourAction::Copy { text: "rgb(21, 18, 14)".to_owned(), colour: colour("#15120E") }),
            "code, whatever the language"
        );
        let swapped = view.activate(Target::History(HistoryTarget::Swap), now);
        assert_eq!(swapped.action, SettingsAction::None);
        assert_eq!(view.history_state.as_ref().and_then(|state| state.current), Some(colour("#E8E6E2")));
    }

    #[test]
    fn the_window_owes_frames_only_while_a_copied_rows_wash_is_held() {
        let mut view = window("en", &PICKS, &[]);
        let now = Instant::now();
        assert!(!view.history_flash_held(), "no copy, no frame owed");
        view.activate(Target::History(HistoryTarget::Format(0)), now);
        assert!(view.history_flash_held());
        assert!(view.history_flash_running(now));
        assert!(!view.history_flash_running(now + std::time::Duration::from_secs(10)), "faded");
        assert!(!view.history_flash_held(), "let go: nothing more to draw");
    }

    #[test]
    fn a_star_asks_for_the_colour_starred_and_keep_on_top_toggles() {
        let mut view = window("fr", &PICKS, &[]);
        let now = Instant::now();
        let star = view.activate(Target::History(HistoryTarget::Star(Group::History, colour("#15120E"))), now);
        assert_eq!(star.action, SettingsAction::Colour(ColourAction::Star(colour("#15120E"))));
        let on = view.activate(Target::History(HistoryTarget::Pin), now);
        assert_eq!(on.action, SettingsAction::Colour(ColourAction::KeepOnTop(true)));
        assert!(view.keeps_on_top());
        let off = view.activate(Target::History(HistoryTarget::Pin), now);
        assert_eq!(off.action, SettingsAction::Colour(ColourAction::KeepOnTop(false)));
    }

    #[test]
    fn a_press_acts_on_the_colour_it_landed_on_even_when_a_pick_lands_before_the_release() {
        let mut view = window("en", &PICKS[1..], &[]);
        let pressed = Target::History(HistoryTarget::Star(Group::History, colour("#15120E")));
        // A pick lands mid-press: every row moves down one place.
        let mut model = test_model::model();
        model.screen_tools.history = PICKS.iter().map(|text| colour(text)).collect();
        view.set_model(model);
        let star = view.activate(pressed, Instant::now());
        assert_eq!(star.action, SettingsAction::Colour(ColourAction::Star(colour("#15120E"))));
        view.activate(Target::History(HistoryTarget::Colour(Group::Favourites, colour("#3CC4D8"))), Instant::now());
        assert_eq!(view.history_state.as_ref().and_then(|state| state.current), Some(colour("#3CC4D8")));
    }

    #[test]
    fn shift_enter_sets_the_second_colour_and_a_short_window_keeps_the_contrast_card_in_reach() {
        let mut view = window("en", &PICKS, &[]);
        let row = Target::History(HistoryTarget::Colour(Group::History, colour("#E8E6E2")));
        view.focus = Some(row);
        let shift = crate::ui::start::StartModifiers { shift: true, ..Default::default() };
        let key = crate::ui::start::StartKeyEvent::Pressed { key: crate::ui::start::StartKey::Enter, modifiers: shift, repeat: false };
        view.on_key(key, Instant::now());
        assert_eq!(view.history_state.as_ref().and_then(|state| state.second), Some(colour("#E8E6E2")));
        let device = RenderDevice::new().expect("a render device");
        for height in [640.0, 560.0, 494.0] {
            view.set_size(crate::render::LogicalSize { width: 320.0, height });
            device
                .draw_pixels(320, height as u32, |context| {
                    SettingsPainter { view: &mut view, palette: &Palette::CORRIDOR }.paint_base(context)
                })
                .expect("drawn");
            let swap = history_hits(&view).into_iter().find(|(_, target)| *target == HistoryTarget::Swap).expect("Swap");
            assert!(swap.0.bottom <= height, "{height}: Swap at {:?}", swap.0);
            assert!(swap.0.top > list_rect(height).bottom, "{height}: the card sits under the list");
        }
    }

    #[test]
    fn a_new_pick_becomes_the_colour_shown_and_a_colour_gone_from_the_lists_is_let_go() {
        let mut view = window("en", &PICKS[1..], &[]);
        assert_eq!(view.history_state.as_ref().and_then(|state| state.current), Some(colour("#3CC4D8")));
        view.activate(Target::History(HistoryTarget::Colour(Group::History, colour("#15120E"))), Instant::now());
        let mut model = test_model::model();
        model.screen_tools.history = PICKS.iter().map(|text| colour(text)).collect();
        view.set_model(model);
        assert_eq!(view.history_state.as_ref().and_then(|state| state.current), Some(colour("#F28C28")), "the newest pick shows");
        let mut gone = test_model::model();
        gone.screen_tools.history = vec![colour("#FFFFFF")];
        view.set_model(gone);
        assert_eq!(view.history_state.as_ref().and_then(|state| state.current), Some(colour("#FFFFFF")));
    }
}
