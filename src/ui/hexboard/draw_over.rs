//! Drawing what lies over the panel: an open menu, and an ask over a scrim
//! that covers everything else.

// -- Std Imports --
use std::time::Instant;

// -- Crate Imports --
use super::acts::BoardPause;
use super::confirms::{Ask, KEY_GAP, tick_parts};
use super::draw::Scene;
use super::item_menu::{BoardMenu, Entry, MenuOf};
use super::pointer::Target;
use super::words::app_words;
use super::BoardPanel;
use crate::config::BarStyle;
use crate::render::theme::Palette;
use crate::render::{Error as RenderError, Fill, Glyph, LogicalRect, RenderContext, Shape, TextAlignment, TextStyle};
use crate::ui::controls::{
    ButtonKind, ButtonState, centred_box, control_plate, draw_button, draw_checkbox, draw_keycap, keycap_width,
};
use crate::ui::copy::{
    BOARD_CLEAR_MENU, BOARD_COPY, BOARD_DELETE, BOARD_EVERYTHING_MENU, BOARD_FOLDER, BOARD_NEVER_FROM, BOARD_OPEN, BOARD_PASTE,
    BOARD_PASTE_PLAIN, BOARD_PAUSE_HALF_HOUR, BOARD_PAUSE_HOUR, BOARD_PAUSE_ON, BOARD_PIN, BOARD_TEXT_ONLY, BOARD_UNPIN,
    HISTORY_CONFIRM_CANCEL, KEY_CTRL, KEY_DELETE, KEY_ENTER, KEY_ESCAPE, KEY_SHIFT, key_line,
};
use crate::ui::glyphs::board_glyphs::{PLAIN_TEXT, SHIELD};
use crate::ui::glyphs::glyph_edit::{EXTERNAL, FOLDER, PIN};
use crate::ui::glyphs::glyph_set::LOCK;
use crate::ui::glyphs::glyph_tools::{BIN, CLIPBOARD, DUPLICATE};
use crate::ui::glyphs::status_glyphs::PAUSE;
use crate::ui::start::{Arming, PREMIUM_RADIUS, flush_shape, panel_shape};
use crate::ui::status::glyph_finish;

const GLYPH: f32 = 16.0;
const ROW_PADDING: f32 = 10.0;
/// The room a separator takes over its line, and where its hairline lies.
const RULE_UP: f32 = 5.0;
const ARM_LINE: f32 = 2.0;

impl BoardPanel {
    pub(super) fn draw_over_all(&self, context: &mut RenderContext<'_>, scene: Scene<'_>) -> Result<(), RenderError> {
        if let Some(menu) = &self.acts.menu {
            self.draw_menu(context, scene, menu)?;
        }
        match &self.acts.ask {
            Some(ask) => self.draw_ask(context, scene, ask),
            None => Ok(()),
        }
    }

    fn draw_menu(&self, context: &mut RenderContext<'_>, scene: Scene<'_>, menu: &BoardMenu) -> Result<(), RenderError> {
        let palette = self.opaque(scene.palette);
        let lines = self.menu_lines(menu.of);
        let (plate, boxes) = self.menu_layout(menu, &lines);
        self.draw_raised(context, palette, scene.at(plate), PREMIUM_RADIUS)?;
        for (index, (line, place)) in lines.iter().zip(boxes).enumerate() {
            let place = scene.at(place);
            if line.separated {
                let top = place.top - RULE_UP;
                let rule = LogicalRect { left: place.left + 6.0, right: place.right - 6.0, top, bottom: top + context.dpi_scale().device_pixel() };
                context.fill_rect(rule, palette.stroke_subtle)?;
            }
            if menu.selected == Some(index) && line.enabled {
                context.fill_shape(&control_plate(self.style, place, 4.0), Fill::Solid(palette.surface_control))?;
            }
            let (glyph, words, note) = self.entry_words(menu.of, line.entry, line.enabled);
            let ink = if line.enabled { palette.text_primary } else { palette.text_disabled };
            let mark = LogicalRect { left: place.left + ROW_PADDING, right: place.left + ROW_PADDING + GLYPH, ..centred_box(place, GLYPH) };
            context.stroke_glyph(glyph, mark, ink, glyph_finish(self.style))?;
            let mut text = LogicalRect { left: mark.right + 10.0, right: place.right - ROW_PADDING, ..place };
            if !note.is_empty() {
                let width = context.measure_text(&note, TextStyle::Caption).width.ceil() + 1.0;
                let aside = LogicalRect { left: text.right - width, ..text };
                let ink = if line.enabled { palette.text_tertiary } else { palette.text_disabled };
                context.draw_text(&note, TextStyle::Caption, aside, ink, TextAlignment::Trailing)?;
                text.right = aside.left - 4.0;
            }
            context.draw_text(&words, TextStyle::Body, text, ink, TextAlignment::Leading)?;
        }
        Ok(())
    }

    /// The glyph, the words and the key of a line of the menu `of`.
    pub(super) fn entry_words(&self, of: MenuOf, entry: Entry, enabled: bool) -> (&'static Glyph, String, String) {
        let catalog = self.catalog;
        let item = match of {
            MenuOf::Item(id) => self.listed.get(id),
            _ => None,
        };
        let text = |key| catalog.text(key).to_owned();
        let none = String::new;
        match entry {
            Entry::Paste => (&CLIPBOARD, text(BOARD_PASTE), text(KEY_ENTER)),
            Entry::Plain if enabled => (&PLAIN_TEXT, text(BOARD_PASTE_PLAIN), key_line(&[KEY_SHIFT, KEY_ENTER], None, catalog)),
            Entry::Plain => (&PLAIN_TEXT, text(BOARD_PASTE_PLAIN), text(BOARD_TEXT_ONLY)),
            Entry::Copy => (&DUPLICATE, text(BOARD_COPY), key_line(&[KEY_CTRL], Some('C'), catalog)),
            Entry::Pin => {
                let words = if item.is_some_and(|item| item.pinned) { BOARD_UNPIN } else { BOARD_PIN };
                (&PIN, text(words), key_line(&[KEY_CTRL], Some('P'), catalog))
            }
            Entry::Delete => (&BIN, text(BOARD_DELETE), text(KEY_DELETE)),
            Entry::Open => (&EXTERNAL, text(BOARD_OPEN), none()),
            Entry::Folder => (&FOLDER, text(BOARD_FOLDER), none()),
            Entry::NeverKeep => (&SHIELD, catalog.fill(BOARD_NEVER_FROM, [&item.and_then(app_words).unwrap_or_default()]), none()),
            Entry::PauseFor(pause) => {
                let words = match pause {
                    BoardPause::HalfHour => BOARD_PAUSE_HALF_HOUR,
                    BoardPause::Hour => BOARD_PAUSE_HOUR,
                    BoardPause::UntilResumed => BOARD_PAUSE_ON,
                };
                (&PAUSE, text(words), none())
            }
            Entry::Clear => (&BIN, text(BOARD_CLEAR_MENU), key_line(&[KEY_CTRL, KEY_SHIFT, KEY_DELETE], None, catalog)),
            Entry::Everything => (&LOCK, text(BOARD_EVERYTHING_MENU), none()),
        }
    }

    fn draw_ask(&self, context: &mut RenderContext<'_>, scene: Scene<'_>, ask: &Ask) -> Result<(), RenderError> {
        let palette = self.opaque(scene.palette);
        let panel = scene.at(LogicalRect { left: 0.0, top: 0.0, right: self.size.width, bottom: self.size.height });
        context.fill_shape(&self.scrim_shape(panel), Fill::Solid(palette.scrim))?;
        let Some(layout) = self.ask_layout() else {
            return Ok(());
        };
        self.draw_raised(context, palette, scene.at(layout.plate), PREMIUM_RADIUS)?;
        for (text, line) in &layout.title {
            context.draw_text(text, TextStyle::BodyStrong, scene.at(*line), palette.text_primary, TextAlignment::Leading)?;
        }
        for (text, line) in &layout.what {
            context.draw_text(text, TextStyle::Caption, scene.at(*line), palette.text_secondary, TextAlignment::Leading)?;
        }
        if let Some((words, row)) = &layout.tick {
            let (mark, text) = tick_parts(scene.at(*row));
            draw_checkbox(context, palette, self.style, mark, ask.ticked, false)?;
            context.draw_text(words, TextStyle::Body, text, palette.text_primary, TextAlignment::Leading)?;
        }
        let cancel = (scene.at(layout.cancel), self.catalog.text(HISTORY_CONFIRM_CANCEL), self.catalog.text(KEY_ESCAPE));
        self.draw_ask_button(context, palette, cancel, (ButtonKind::Plain, self.button_state(Target::Cancel)))?;
        let place = scene.at(layout.accept);
        let state = ButtonState { disabled: ask.is_arming(), ..self.button_state(Target::Accept) };
        let accept = (place, self.catalog.text(ask.accept_words()), self.catalog.text(KEY_ENTER));
        self.draw_ask_button(context, palette, accept, (ButtonKind::Accent, state))?;
        if state.disabled { draw_arming(context, palette, place, &ask.arming) } else { Ok(()) }
    }

    /// A button with the key that does it after its words.
    fn draw_ask_button(
        &self,
        context: &mut RenderContext<'_>,
        palette: &Palette,
        (place, words, key): (LogicalRect, &str, &str),
        (kind, state): (ButtonKind, ButtonState),
    ) -> Result<(), RenderError> {
        draw_button(context, palette, self.style, place, "", kind, state)?;
        let accent = kind == ButtonKind::Accent;
        let style = if accent { TextStyle::CaptionStrong } else { TextStyle::Caption };
        let ink = match () {
            () if state.disabled => palette.text_disabled,
            () if accent => palette.on_accent,
            () => palette.text_primary,
        };
        let width = context.measure_text(words, style).width.ceil();
        let cap = keycap_width(context.measure_text(key, TextStyle::Label).width);
        let left = (place.left + place.right - width - KEY_GAP - cap) / 2.0;
        context.draw_text(words, style, LogicalRect { left, right: left + width + 1.0, ..place }, ink, TextAlignment::Leading)?;
        let chip = LogicalRect { left: left + width + KEY_GAP, right: left + width + KEY_GAP + cap, ..centred_box(place, 16.0) };
        if !accent {
            return draw_keycap(context, palette, self.style, key, chip.left, (chip.top + chip.bottom) / 2.0, false).map(|_| ());
        }
        context.outline_shape(&control_plate(self.style, chip, 3.0), ink)?;
        context.draw_text(key, TextStyle::Label, chip, ink, TextAlignment::Center)
    }

    /// The panel's own outline, so the scrim leaves no corner out.
    fn scrim_shape(&self, panel: LogicalRect) -> Shape {
        match self.style {
            BarStyle::Premium => flush_shape(panel, self.frame.flush),
            BarStyle::Console => panel_shape(self.style, panel),
        }
    }
}

/// The line along the foot of the button at `place`, as far as it has armed.
pub(super) fn draw_arming(context: &mut RenderContext<'_>, palette: &Palette, place: LogicalRect, arming: &Arming) -> Result<(), RenderError> {
    let share = arming.share(Instant::now());
    let run = LogicalRect { left: place.left + 3.0, right: place.left + 3.0 + (place.width() - 6.0) * share, top: place.bottom - ARM_LINE, ..place };
    context.fill_rect(run, palette.accent)
}
