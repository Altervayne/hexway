//! The window with a version's notes, as a mode of the settings view: a title
//! bar with Close alone, the version over the notes, which scroll, and what
//! can be decided under them. Escape and Close decide nothing.

// -- Crate Imports --
use super::super::caption_mark::CaptionMark;
use super::super::geometry::{Regions, TITLE_HEIGHT};
use super::super::outcome::{SettingsAction, SettingsOutcome};
use super::super::pages::Page;
use super::super::row_controls::RowButton;
use super::super::target::Target;
use super::super::{SettingsModel, SettingsView};
use crate::config::BarStyle;
use crate::locale::Catalog;
use crate::render::theme::Palette;
use crate::render::{
    Error as RenderError, LogicalPoint, LogicalRect, LogicalSize, RenderContext, TextAlignment, TextStyle,
};
use crate::ui::controls::{BUTTON_HEIGHT, ButtonKind, button_width};
use crate::ui::glyphs::draw_logo;
use crate::ui::start::{StartKey, StartKeyEvent};
use crate::ui::update::{CardButton, DETAILS_WIDTH, DetailsFace, LaidNotes, UpdateAct, draw_notes, lay_notes};

/// The sides' padding, the band over the notes with its logo, and the band
/// under them.
const PADDING: f32 = 24.0;
const HEAD_PADDING: (f32, f32) = (20.0, 16.0);
const LOGO: f32 = 48.0;
const LOGO_GAP: f32 = 16.0;
const FOOT: f32 = 56.0;
/// The notes' room above, and under the last one with its own gap.
const NOTES_PADDING: (f32, f32) = (4.0, 12.0);
/// How far an arrow key scrolls.
const ARROW: f32 = 40.0;

/// What the window holds: its words, and its notes laid out once.
#[derive(Clone, Debug)]
pub(in crate::ui::settings) struct DetailsWindow {
    face: DetailsFace,
    laid: Option<(BarStyle, LaidNotes)>,
}

impl Regions {
    /// The window's regions: the version's band as the header, the notes as
    /// the viewport, what can be decided as the status band.
    pub(in crate::ui::settings) fn update_details(size: LogicalSize, lines: usize) -> Regions {
        let across = |top: f32, bottom: f32| LogicalRect { left: 0.0, top, right: size.width, bottom };
        let words = 28.0 + 16.0 * lines as f32;
        let head = TITLE_HEIGHT + HEAD_PADDING.0 + LOGO.max(words) + HEAD_PADDING.1;
        let foot = (size.height - FOOT).max(head);
        Regions {
            title: across(0.0, TITLE_HEIGHT),
            rail: LogicalRect::default(),
            header: across(TITLE_HEIGHT, head),
            viewport: across(head, foot),
            status: across(foot, size.height),
            column_left: PADDING,
            column_width: size.width - PADDING * 2.0,
        }
    }
}

impl SettingsView {
    /// The window's view over `model`, showing `face`.
    pub fn update_window(model: SettingsModel, style: BarStyle, catalog: &'static Catalog, face: DetailsFace) -> SettingsView {
        let mut view = SettingsView::new(model, style, catalog);
        view.size = LogicalSize { width: DETAILS_WIDTH, ..view.size };
        view.page = Page::Update;
        view.focus = None;
        view.details = Some(DetailsWindow { face, laid: None });
        view
    }

    /// Whether this view is the window with a version's notes.
    pub fn is_update_window(&self) -> bool {
        self.page == Page::Update
    }

    /// Show `face` from the next frame on; `false` when it already does.
    pub fn set_update_face(&mut self, face: DetailsFace) -> bool {
        match self.details.as_ref() {
            Some(shown) if shown.face == face => false,
            _ => {
                self.details = Some(DetailsWindow { face, laid: None });
                true
            }
        }
    }

    pub(in crate::ui::settings) fn update_regions(&self) -> Regions {
        let extra = self.details.as_ref().is_some_and(|shown| shown.face.language.is_some());
        Regions::update_details(self.size, 1 + usize::from(extra))
    }

    /// Draw the whole window.
    pub(in crate::ui::settings) fn draw_update_window(
        &mut self,
        context: &mut RenderContext<'_>,
        palette: &Palette,
    ) -> Result<(), RenderError> {
        let Some(shown) = &mut self.details else {
            return Ok(());
        };
        // The words stay in the view: its regions follow their lines.
        let mut drawing = DetailsWindow { face: shown.face.clone(), laid: shown.laid.take() };
        let drawn = self.draw_details(context, palette, &mut drawing);
        self.details = Some(drawing);
        drawn
    }

    fn draw_details(
        &mut self,
        context: &mut RenderContext<'_>,
        palette: &Palette,
        shown: &mut DetailsWindow,
    ) -> Result<(), RenderError> {
        let regions = self.update_regions();
        context.fill_rect(LogicalRect { left: 0.0, top: 0.0, right: self.size.width, bottom: self.size.height }, palette.surface_base)?;
        self.draw_fixed_title(context, palette, regions.title, (CaptionMark::Hexway, &shown.face.title), None)?;
        self.draw_details_head(context, palette, &shown.face, regions.header)?;
        self.draw_details_notes(context, palette, shown, regions.viewport)?;
        self.draw_details_foot(context, palette, &shown.face, regions.status)
    }

    fn draw_details_head(
        &mut self,
        context: &mut RenderContext<'_>,
        palette: &Palette,
        face: &DetailsFace,
        head: LogicalRect,
    ) -> Result<(), RenderError> {
        let middle = (head.top + HEAD_PADDING.0 + head.bottom - HEAD_PADDING.1) / 2.0;
        let logo = LogicalRect { left: PADDING, top: middle - LOGO / 2.0, right: PADDING + LOGO, bottom: middle + LOGO / 2.0 };
        draw_logo(context, logo, &palette.logo, 1.0)?;
        let words = 28.0 + if face.language.is_some() { 32.0 } else { 16.0 };
        let mut top = middle - words / 2.0;
        let mut line = |height: f32| {
            let bounds = LogicalRect { left: logo.right + LOGO_GAP, top, right: head.right - PADDING, bottom: top + height };
            top += height;
            bounds
        };
        context.draw_text(&face.heading, TextStyle::Heading, line(28.0), palette.text_primary, TextAlignment::Leading)?;
        for text in [Some(&face.line), face.language.as_ref()].into_iter().flatten() {
            context.draw_text(text, TextStyle::Caption, line(16.0), palette.text_secondary, TextAlignment::Leading)?;
        }
        self.draw_details_rule(context, palette, head.bottom)
    }

    /// A band's hairline over `y`.
    fn draw_details_rule(&self, context: &mut RenderContext<'_>, palette: &Palette, y: f32) -> Result<(), RenderError> {
        let scale = context.dpi_scale();
        let bottom = scale.snap(y);
        let rule = LogicalRect { left: 0.0, top: bottom - scale.device_pixel(), right: self.size.width, bottom };
        context.fill_rect(rule, self.divider_ink(palette))
    }

    fn draw_details_notes(
        &mut self,
        context: &mut RenderContext<'_>,
        palette: &Palette,
        shown: &mut DetailsWindow,
        viewport: LogicalRect,
    ) -> Result<(), RenderError> {
        let notes = match &shown.face.notes {
            Ok(notes) => notes,
            Err(none) => {
                self.layout.height = 0.0;
                let line = LogicalRect { left: PADDING, top: viewport.top + PADDING, right: viewport.right - PADDING, bottom: viewport.top + PADDING + 20.0 };
                return context.draw_text(none, TextStyle::BodyStrong, line, palette.text_primary, TextAlignment::Leading);
            }
        };
        if shown.laid.as_ref().is_none_or(|(style, _)| *style != self.style) {
            let laid = lay_notes(notes, viewport.width() - PADDING * 2.0, self.style, &|text, style| context.measure_text(text, style).width);
            shown.laid = Some((self.style, laid));
        }
        let Some((_, laid)) = &shown.laid else {
            return Ok(());
        };
        self.layout.height = NOTES_PADDING.0 + laid.height + NOTES_PADDING.1;
        self.scroll = self.scroll.clamp(0.0, self.scroll_limit());
        let origin = LogicalPoint { x: PADDING, y: viewport.top + NOTES_PADDING.0 - self.scroll };
        let look = (palette, self.style);
        context.with_clip(viewport, |context| draw_notes(context, look, laid, origin, viewport))?;
        self.draw_thumb(context, palette)
    }

    fn draw_details_foot(
        &mut self,
        context: &mut RenderContext<'_>,
        palette: &Palette,
        face: &DetailsFace,
        foot: LogicalRect,
    ) -> Result<(), RenderError> {
        self.draw_details_rule(context, palette, foot.top)?;
        let middle = (foot.top + foot.bottom) / 2.0;
        let across = |left: f32, right: f32, height: f32| LogicalRect { left, top: middle - height / 2.0, right, bottom: middle + height / 2.0 };
        if let Some(skipped) = &face.skipped {
            let line = across(PADDING, foot.right - PADDING, 16.0);
            context.draw_text(skipped, TextStyle::Caption, line, palette.text_secondary, TextAlignment::Leading)?;
        }
        let mut places: Vec<(LogicalRect, &CardButton)> = Vec::new();
        if let Some(button) = &face.left {
            places.push((across(PADDING, PADDING + button_width(context, &button.label, false), BUTTON_HEIGHT), button));
        }
        let mut right = foot.right - PADDING;
        let after = places.len();
        for button in face.right.iter().rev() {
            let bounds = across(right - button_width(context, &button.label, false), right, BUTTON_HEIGHT);
            places.insert(after, (bounds, button));
            right = bounds.left - 8.0;
        }
        for (bounds, button) in places {
            let kind = if button.accent { ButtonKind::Accent } else { ButtonKind::Plain };
            let look = RowButton { label: &button.label, target: Target::Update(button.act), kind, disabled: false };
            self.draw_row_button(context, palette, bounds, look)?;
        }
        Ok(())
    }

    /// A key in the window: Escape closes it, Tab walks its buttons, Enter and
    /// Space choose the one focused, the rest scroll the notes.
    pub(in crate::ui::settings) fn update_key(&mut self, event: StartKeyEvent) -> SettingsOutcome {
        let page = self.regions().viewport.height() - ARROW;
        let to = match event {
            StartKeyEvent::Pressed { key: StartKey::Escape, repeat: false, .. } => return act(UpdateAct::CloseDetails),
            StartKeyEvent::Pressed { key: StartKey::Tab, modifiers, .. } => return self.walk_update_buttons(!modifiers.shift),
            StartKeyEvent::Pressed { key: StartKey::Enter, repeat: false, .. } | StartKeyEvent::Character(' ') => {
                return match self.focus.filter(|_| self.focus_visible) {
                    Some(Target::Update(chosen)) => act(chosen),
                    _ => SettingsOutcome::unchanged(),
                };
            }
            StartKeyEvent::Pressed { key, .. } => match key {
                StartKey::Up => self.scroll - ARROW,
                StartKey::Down => self.scroll + ARROW,
                StartKey::PageUp => self.scroll - page,
                StartKey::PageDown => self.scroll + page,
                StartKey::Home => 0.0,
                StartKey::End => self.scroll_limit(),
                _ => return SettingsOutcome::unchanged(),
            },
            _ => return SettingsOutcome::unchanged(),
        };
        let to = to.clamp(0.0, self.scroll_limit()).round();
        let before = std::mem::replace(&mut self.scroll, to);
        SettingsOutcome::redraw(self.scroll != before)
    }

    fn walk_update_buttons(&mut self, forward: bool) -> SettingsOutcome {
        let stops: Vec<Target> = self.hits.iter().map(|(_, target)| *target).filter(|target| matches!(target, Target::Update(_))).collect();
        let at = stops.iter().position(|stop| self.focus == Some(*stop));
        let next = match (at, forward) {
            (Some(at), true) => (at + 1) % stops.len(),
            (Some(at), false) => (at + stops.len() - 1) % stops.len(),
            (None, true) => 0,
            (None, false) => stops.len().saturating_sub(1),
        };
        (self.focus, self.focus_visible) = (stops.get(next).copied(), true);
        SettingsOutcome::redraw(true)
    }
}

fn act(chosen: UpdateAct) -> SettingsOutcome {
    SettingsOutcome::action(SettingsAction::Update(chosen))
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::{SettingsAction, SettingsView, UpdateAct};
    use crate::config::BarStyle;
    use crate::locale::{Catalog, offered_languages};
    use crate::render::theme::Palette;
    use crate::render::{LayerPainter, RenderDevice};
    use crate::ui::glass_frame_tests::Frame;
    use crate::ui::settings::{SettingsPainter, test_model};
    use crate::ui::start::{StartKey, StartKeyEvent, StartModifiers};
    use crate::ui::update::sample_tests::{AT, offered};
    use crate::ui::update::{details_face, details_size};

    fn view(tag: &str, style: BarStyle, room: f32) -> SettingsView {
        let catalog = Catalog::bundled(tag).expect("bundled");
        let mut state = offered();
        state.act(UpdateAct::Details, std::time::Instant::now());
        let face = details_face(state.details().expect("the notes"), AT.day, catalog);
        let size = details_size(&face, room);
        let mut view = SettingsView::update_window(test_model::model(), style, catalog, face);
        view.set_size(size);
        view
    }

    fn draw(device: &RenderDevice, view: &mut SettingsView) -> Frame {
        let palette = Palette::CORRIDOR;
        let size = view.size;
        let mut painter = SettingsPainter { view, palette: &palette };
        Frame::of(device, &mut painter as &mut dyn LayerPainter, size, 96)
    }

    fn press(view: &mut SettingsView, key: StartKey) -> SettingsAction {
        let event = StartKeyEvent::Pressed { key, modifiers: StartModifiers::default(), repeat: false };
        view.on_key(event, std::time::Instant::now()).action
    }

    #[test]
    fn the_keys_scroll_the_notes_walk_the_buttons_and_escape_decides_nothing() {
        let device = RenderDevice::new().expect("a render device");
        let mut view = view("en", BarStyle::Premium, 700.0);
        draw(&device, &mut view);
        press(&mut view, StartKey::End);
        assert!(view.scroll > 0.0 && view.scroll == view.scroll_limit().round());
        press(&mut view, StartKey::Home);
        assert_eq!(view.scroll, 0.0);
        assert_eq!(press(&mut view, StartKey::Enter), SettingsAction::None, "nothing is focused yet");
        let mut walked = Vec::new();
        for _ in 0..4 {
            press(&mut view, StartKey::Tab);
            walked.push(press(&mut view, StartKey::Enter));
        }
        let acts = [UpdateAct::Skip, UpdateAct::Later, UpdateAct::Update, UpdateAct::Skip];
        assert_eq!(walked, acts.map(SettingsAction::Update));
        assert_eq!(press(&mut view, StartKey::Escape), SettingsAction::Update(UpdateAct::CloseDetails));
    }

    #[test]
    fn the_window_is_solid_and_its_thumb_starts_under_the_rule_in_every_language() {
        let device = RenderDevice::new().expect("a render device");
        for tag in ["en", "fr"] {
            let mut view = view(tag, BarStyle::Premium, 700.0);
            let frame = draw(&device, &mut view);
            let (size, notes) = (view.size, view.regions().viewport);
            for y in [notes.top - 8.0, notes.top + 2.0, notes.bottom - 2.0, size.height - 2.0] {
                assert_eq!(frame.pixel(2.0, y)[3], 255.0, "{tag} at {y}");
            }
            let beside = |y: f32| (1..8).any(|step| frame.pixel(size.width - step as f32, y) != frame.pixel(2.0, y));
            assert!(!beside(notes.top - 4.0) && beside(notes.top + 12.0), "{tag}");
        }
    }

    #[test]
    fn the_buttons_stay_in_the_window_in_every_language_and_only_close_is_in_the_title() {
        let device = RenderDevice::new().expect("a render device");
        for tag in offered_languages() {
            for style in [BarStyle::Premium, BarStyle::Console] {
                let mut view = view(tag, style, 480.0);
                draw(&device, &mut view);
                let mut right = 0.0;
                let updates = view.hits.iter().filter(|(_, target)| matches!(target, super::Target::Update(_)));
                for (bounds, target) in updates {
                    assert!(bounds.left >= right && bounds.right <= view.size.width, "{tag} {target:?} {bounds:?}");
                    assert!(bounds.bottom <= view.size.height);
                    right = bounds.right;
                }
                let captions = view.hits.iter().filter(|(_, target)| matches!(target, super::Target::Caption(_))).count();
                assert_eq!(captions, 1);
            }
        }
    }
}
