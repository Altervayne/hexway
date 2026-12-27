//! The chip's state and layout: what it shows, worded in the language active
//! when it is set, how wide that makes it, and its buttons' places, so a
//! click lands on what was drawn. Running, it is 360 wide; a pause notice or
//! an end line is as wide as its text, within the width the screen leaves it.

// -- Crate Imports --
use super::{LineOffer, RunChipAction, RunChipView, WordedMode};
use crate::config::BarStyle;
use crate::locale::{Catalog, TextKey};
use crate::render::{LogicalPoint, LogicalRect, MeasureContext, TextStyle};
use crate::ui::PointerEvent;
use crate::ui::copy::{JUMP_REMOVE, SHOW_ITS_CARD, seconds_text};

/// The chip's height, its width while a step runs, and the margin around it
/// its elevation is drawn in.
pub(super) const HEIGHT: f32 = 32.0;
/// Its height while a line carries a note under it.
pub(super) const NOTE_HEIGHT: f32 = 48.0;
/// A colour line's swatch.
pub(super) const SWATCH: f32 = 16.0;
const RUNNING_WIDTH: f32 = 360.0;
pub(super) const MARGIN: f32 = 8.0;
/// The narrowest an end line makes it.
const MINIMUM_WIDTH: f32 = 200.0;
/// A chip button's padding and the gap between parts.
pub(super) const BUTTON_PADDING: f32 = 8.0;
pub(super) const GAP: f32 = 8.0;
/// The close and Stop buttons.
pub(super) const CLOSE_SIDE: f32 = 24.0;

/// The word on the button that undoes what a line says was done, on the one
/// that keeps Bluetooth off, and on Retry, a pause's and a failed revert's.
const UNDO: TextKey = TextKey::new("common.undo");
const KEEP_OFF: TextKey = TextKey::new("status.keep_off");
const RETRY: TextKey = TextKey::new("run_chip.retry");
const HIDE_AGAIN: TextKey = TextKey::new("taskbar.hide_again");
const TRY_AGAIN: TextKey = TextKey::new("taskbar.try_again");
const SWITCH_TO: TextKey = TextKey::new("run_chip.switch_to");
const HISTORY: TextKey = TextKey::new("run_chip.history");
const KEYBOARD: TextKey = TextKey::new("run_chip.keyboard");

/// The word on the button a line offers.
pub(super) fn offer_label(offer: LineOffer) -> TextKey {
    match offer {
        LineOffer::Undo => UNDO,
        LineOffer::KeepOff => KEEP_OFF,
        LineOffer::RetryBluetooth => RETRY,
        LineOffer::HideTaskbarAgain => HIDE_AGAIN,
        LineOffer::RetryTaskbar => TRY_AGAIN,
        LineOffer::SwitchTo => SWITCH_TO,
        LineOffer::RemoveFromList => JUMP_REMOVE,
        LineOffer::ColourHistory | LineOffer::History => HISTORY,
        LineOffer::Keyboard => KEYBOARD,
        LineOffer::ModuleCard(_) => SHOW_ITS_CARD,
    }
}

/// The pause notice's buttons, in order.
pub(super) const PAUSE_BUTTONS: [(TextKey, RunChipAction); 3] = [
    (RETRY, RunChipAction::Retry),
    (TextKey::new("run_chip.skip"), RunChipAction::Skip),
    (TextKey::new("run_chip.stop"), RunChipAction::Stop),
];

/// The longest count down a pause shows, in milliseconds.
const LONGEST_COUNT_DOWN: u32 = 30_000;

/// The run chip as drawn.
#[derive(Debug, Default)]
pub struct RunChip {
    /// What it shows, worded.
    pub(super) view: Option<RunChipView<String>>,
    /// The language it was worded in.
    pub(super) catalog: Option<&'static Catalog>,
    pub(super) style: Option<BarStyle>,
    /// Where each button was drawn last frame.
    pub(super) hits: Vec<(LogicalRect, RunChipAction)>,
    pub(super) hover: Option<RunChipAction>,
    pub(super) pressed: Option<RunChipAction>,
    /// Its menu is open: the plate wears the held frame.
    pub(super) held: bool,
    /// Where the plate was drawn last frame.
    pub(super) plate: LogicalRect,
}

impl RunChip {
    /// The margin between the chip's window and its plate, on every side.
    pub const PLATE_MARGIN: f32 = MARGIN;

    /// Show `view` in `catalog`'s language, or nothing. Reports whether what
    /// it shows changed.
    pub fn set_view(
        &mut self,
        view: Option<RunChipView>,
        style: BarStyle,
        catalog: &'static Catalog,
    ) -> bool {
        let view = view.map(|view| view.worded(catalog));
        let same_catalog = self
            .catalog
            .is_some_and(|shown| std::ptr::eq(shown, catalog));
        let changed = view != self.view || Some(style) != self.style || !same_catalog;
        self.view = view;
        self.catalog = Some(catalog);
        self.style = Some(style);
        if self.view.is_none() {
            self.hover = None;
            self.pressed = None;
        }
        changed
    }

    pub fn is_shown(&self) -> bool {
        self.view.is_some()
    }

    /// Hold the plate while its menu is open, or let it go. Reports whether
    /// that changed.
    pub fn set_held(&mut self, held: bool) -> bool {
        std::mem::replace(&mut self.held, held) != held
    }

    /// Whether `position` (chip-window DIPs) is on the plate as last drawn,
    /// not in the margin around it.
    pub fn on_plate(&self, position: LogicalPoint) -> bool {
        self.view.is_some() && self.plate.contains(position)
    }

    /// The language the chip is worded in.
    pub(super) fn catalog(&self) -> &'static Catalog {
        self.catalog.unwrap_or(Catalog::english())
    }

    /// The window's size in DIPs for what it shows, at most `maximum_width`
    /// wide: the chip and the margin around it.
    pub fn window_size(&self, measure: &MeasureContext<'_>, maximum_width: f32) -> (f32, f32) {
        let chip = self.chip_width(measure).min(maximum_width - MARGIN * 2.0);
        (chip + MARGIN * 2.0, self.chip_height() + MARGIN * 2.0)
    }

    /// How tall the chip itself is: a line with a note under it takes two.
    pub(super) fn chip_height(&self) -> f32 {
        match self.view.as_ref().map(|view| &view.mode) {
            Some(WordedMode::Ended { note: Some(_), .. }) => NOTE_HEIGHT,
            _ => HEIGHT,
        }
    }

    /// How wide the chip itself is.
    fn chip_width(&self, measure: &MeasureContext<'_>) -> f32 {
        let catalog = self.catalog();
        let caption = |text: &str| measure.measure_text(text, TextStyle::Caption).width.ceil();
        let width = match self.view.as_ref().map(|view| &view.mode) {
            None | Some(WordedMode::Running { .. }) => RUNNING_WIDTH,
            Some(WordedMode::Paused { notice, .. }) => {
                let buttons: f32 = PAUSE_BUTTONS
                    .iter()
                    .map(|(label, _)| caption(catalog.text(*label)) + BUTTON_PADDING * 2.0 + GAP)
                    .sum();
                let count_down = caption(&seconds_text(LONGEST_COUNT_DOWN, catalog));
                12.0 + 10.0 + GAP + caption(notice) + GAP + buttons + count_down + 12.0
            }
            Some(WordedMode::Ended { line, failed, offer, swatch, note }) => {
                let pip = if *failed { 10.0 + GAP } else { 0.0 };
                let swatch = if swatch.is_some() { SWATCH + GAP } else { 0.0 };
                let label = |offer| caption(catalog.text(offer_label(offer))) + BUTTON_PADDING * 2.0 + GAP;
                let button = offer.map_or(0.0, label);
                let words = caption(line).max(note.as_deref().map_or(0.0, caption));
                12.0 + pip + swatch + words + GAP + button + CLOSE_SIDE + 4.0
            }
        };
        width.max(MINIMUM_WIDTH).ceil()
    }

    /// Fold a pointer event in (chip-window DIPs). Returns whether to draw
    /// again and the button a completed click chose.
    pub fn on_pointer(&mut self, event: PointerEvent) -> (bool, Option<RunChipAction>) {
        let before = (self.hover, self.pressed);
        let mut chosen = None;
        match event {
            PointerEvent::Moved { position } => self.hover = self.hit(position),
            PointerEvent::Exited => {
                self.hover = None;
                self.pressed = None;
            }
            PointerEvent::Pressed { position } => self.pressed = self.hit(position),
            PointerEvent::Released { position } => {
                let hit = self.hit(position);
                if hit.is_some() && hit == self.pressed.take() {
                    chosen = hit;
                }
            }
        }
        ((self.hover, self.pressed) != before, chosen)
    }

    fn hit(&self, position: LogicalPoint) -> Option<RunChipAction> {
        self.hits
            .iter()
            .find(|(bounds, _)| bounds.contains(position))
            .map(|(_, action)| *action)
    }
}
