//! The converter window as a mode of the settings view: the same frame,
//! title bar, hover, press, focus and caret, with the converter's body in
//! place of the rail and the page. Its title bar has no maximize and no Back:
//! Keep on top, Minimize and Close, and the window sizes from its edges. What
//! a control asks of the application goes out as an action, since the
//! clipboard and the window's place among the others are the application's.
//! Its keys and pointer are in `converter_input`.

// -- Std Imports --
use std::time::Instant;

// -- Crate Imports --
use super::caption_mark::CaptionMark;
use super::geometry::{Regions, TITLE_HEIGHT};
use super::outcome::{SettingsAction, SettingsOutcome};
use super::target::Target;
use super::{Page, SettingsView};
use crate::config::BarStyle;
use crate::locale::Catalog;
use crate::render::theme::Palette;
use crate::render::{Error as RenderError, LogicalRect, LogicalSize, RenderContext};
use crate::ui::converter::{
    CONVERTER_TITLE, ConverterMemory, ConverterModel, ConverterState, ConverterTarget, ConverterTip, Scene,
    Side, draw_converter_body,
};
use crate::ui::glyphs::glyph_instruments::SWAP;
use crate::ui::settings::model::SettingsModel;
use crate::ui::start::Prefill;

/// What the converter window asks of the application.
#[derive(Clone, Debug, PartialEq)]
pub enum ConverterAction {
    /// Put the result with its unit on the clipboard.
    Copy(String),
    /// Keep the window above the others, or not.
    KeepOnTop(bool),
    /// A letter went into the picker's jump: the application wakes the
    /// window when the letters' time is up.
    JumpTyped,
}

impl Regions {
    /// The converter window's regions: its title bar, and the whole window
    /// as the viewport its controls answer in.
    pub(in crate::ui) fn converter(size: LogicalSize) -> Regions {
        let title = LogicalRect { left: 0.0, top: 0.0, right: size.width, bottom: TITLE_HEIGHT };
        let nothing = LogicalRect::default();
        let viewport = LogicalRect { left: 0.0, top: 0.0, right: size.width, bottom: size.height };
        Regions { title, rail: nothing, header: nothing, viewport, status: nothing, column_left: 0.0, column_width: 0.0 }
    }
}

impl SettingsView {
    /// The converter window's view over `model`, as `memory` last left the
    /// converter, showing `prefill` when an answer opens it; the From field
    /// has the focus, its text selected.
    pub fn converter_window(
        model: SettingsModel,
        style: BarStyle,
        catalog: &'static Catalog,
        (memory, prefill): (ConverterMemory, Option<&Prefill>),
    ) -> SettingsView {
        let mut view = SettingsView::new(model, style, catalog);
        view.size = memory.window_size();
        view.page = Page::Converter;
        view.focus = Some(Target::Converter(ConverterTarget::Field(Side::From)));
        view.converter = ConverterModel::opened(memory, catalog).map(ConverterState::new);
        if let Some(prefill) = prefill {
            view.converter_prefill(prefill);
        }
        view
    }

    /// Whether this view is the converter window.
    pub fn is_converter(&self) -> bool {
        self.page == Page::Converter
    }

    /// What the converter remembers for the session, for its next window:
    /// its kinds and units, and the size it was asked to have.
    pub fn converter_memory(&self) -> Option<ConverterMemory> {
        self.converter.as_ref().map(|state| state.model.memory().clone())
    }

    /// The window's client size as it is now.
    pub fn converter_size(&self) -> LogicalSize {
        self.size
    }

    /// Show what an answer in Start hands over, the field it lands in focused
    /// with its text selected. Reports whether the window changed.
    pub fn converter_prefill(&mut self, prefill: &Prefill) -> bool {
        let catalog = self.catalog;
        let Some(state) = self.converter.as_mut() else {
            return false;
        };
        if !state.apply_prefill(prefill, catalog) {
            return false;
        }
        state.clear_search();
        state.close_picker();
        state.rail.reveal();
        self.focus = Some(Target::Converter(state.prefill_stop(prefill)));
        // The caret starts at the field's start again, not where the old text slid it.
        self.caret = None;
        self.caret_generation += 1;
        true
    }

    /// The check Copy shows after a copy, at `now`: `None` when it shows
    /// none, else whether it still shows; one whose time is up is let go.
    pub fn converter_copied_flash(&mut self, now: Instant) -> Option<bool> {
        self.converter.as_mut()?.settle_copied(now)
    }

    /// Draw the whole window.
    pub(super) fn draw_converter(&mut self, context: &mut RenderContext<'_>, palette: &Palette) -> Result<(), RenderError> {
        let regions = self.regions();
        let catalog = self.catalog;
        let pin = (Target::Converter(ConverterTarget::Pin), self.converter.as_ref().is_some_and(|state| state.pinned));
        self.draw_fixed_title(context, palette, regions.title, (CaptionMark::Glyph(&SWAP), catalog.text(CONVERTER_TITLE)), Some(pin))?;
        let Some(state) = self.converter.as_mut() else {
            return Ok(());
        };
        state.model.refresh(catalog);
        let as_converter = |target: Option<Target>| match target {
            Some(Target::Converter(converter)) => Some(converter),
            _ => None,
        };
        let now = Instant::now();
        let scene = Scene {
            state,
            catalog,
            palette,
            style: self.style,
            hover: as_converter(self.hover),
            pressed: as_converter(self.pressed),
            focus: as_converter(self.focus),
            focus_visible: self.focus_visible,
            copied: state.shows_copied(now),
            chip: state.jump_text(now),
            scroll: self.text_pointer.scroll(),
            size: self.size,
        };
        let drawn = draw_converter_body(context, &scene)?;
        state.layouts = drawn.layouts;
        state.rail.settle(drawn.rail.0, drawn.rail.1);
        state.settle_picker(drawn.picker);
        let stale = std::mem::take(&mut state.hover_stale);
        self.caret = drawn.caret;
        self.hits.extend(drawn.hits.into_iter().map(|(bounds, target)| (bounds, Target::Converter(target))));
        // A wheel moved a list under a pointer at rest: read what it rests on.
        if stale {
            self.hover = self.pointer_at.and_then(|at| self.hit_at(at));
        }
        Ok(())
    }

    /// What activating a control of the converter window does.
    pub(super) fn converter_activate(&mut self, target: ConverterTarget, began: Instant) -> SettingsOutcome {
        let catalog = self.catalog;
        match target {
            ConverterTarget::Category(_) | ConverterTarget::Hit(_) | ConverterTarget::SearchClear => {
                return self.converter_rail_activate(target);
            }
            ConverterTarget::Tool(_) => return self.converter_tool_activate(target),
            ConverterTarget::RowCopy(at) => return self.converter_copy_row(at, began),
            ConverterTarget::Mode(_) | ConverterTarget::Width(_) | ConverterTarget::ModeChoice | ConverterTarget::WidthChoice => {
                return self.converter_choose(target, true);
            }
            ConverterTarget::Unit(side) => return self.converter_toggle_picker(side),
            ConverterTarget::Picker(unit) => return self.converter_pick(unit),
            _ => {}
        }
        let Some(state) = self.converter.as_mut() else {
            return SettingsOutcome::unchanged();
        };
        match target {
            ConverterTarget::Pin => {
                state.pinned = !state.pinned;
                SettingsOutcome::action(SettingsAction::Converter(ConverterAction::KeepOnTop(state.pinned)))
            }
            ConverterTarget::Swap => {
                state.model.swap(catalog);
                self.caret = None;
                self.caret_generation += 1;
                SettingsOutcome::redraw(true)
            }
            ConverterTarget::Copy => match state.model.copy_text(catalog) {
                Some(text) => {
                    state.copied_at = Some(began);
                    state.copied_row = None;
                    SettingsOutcome::action(SettingsAction::Converter(ConverterAction::Copy(text)))
                }
                None => SettingsOutcome::unchanged(),
            },
            // A field, the search box and the rail take the focus at the
            // press; the picker's sheet takes the press and does nothing.
            ConverterTarget::Field(_)
            | ConverterTarget::Row(_)
            | ConverterTarget::Dpi
            | ConverterTarget::Search
            | ConverterTarget::Rail
            | ConverterTarget::PickerSheet => SettingsOutcome::unchanged(),
            // The press did the work; the release lets the thumb's ink rest and
            // reads what the pointer is over again, the list having moved.
            ConverterTarget::Thumb(_) | ConverterTarget::Track(_) => {
                state.hover_stale = true;
                SettingsOutcome::redraw(true)
            }
            ConverterTarget::Category(_)
            | ConverterTarget::Hit(_)
            | ConverterTarget::SearchClear
            | ConverterTarget::Tool(_)
            | ConverterTarget::RowCopy(_)
            | ConverterTarget::Mode(_)
            | ConverterTarget::Width(_)
            | ConverterTarget::ModeChoice
            | ConverterTarget::WidthChoice
            | ConverterTarget::Unit(_)
            | ConverterTarget::Picker(_) => SettingsOutcome::unchanged(),
        }
    }

    /// The tip the pointer's rest or the keyboard's focus calls for: Swap's,
    /// or a unit's line in the open picker, with where its control sits.
    pub fn converter_tip(&self) -> Option<ConverterTip> {
        let state = self.converter.as_ref().filter(|_| self.active)?;
        let at = |target: ConverterTarget| {
            let anchor = self.hits.iter().find(|(_, hit)| *hit == Target::Converter(target)).map(|(bounds, _)| *bounds)?;
            state.tip_at(target, anchor, self.catalog)
        };
        let hovered = match self.hover {
            Some(Target::Converter(target)) => at(target),
            _ => None,
        };
        // The keyboard's focus on Swap tells at once, unless the pointer rests
        // on a control with a tip of its own.
        let focused = self.focus_visible && self.focus == Some(Target::Converter(ConverterTarget::Swap));
        hovered.or_else(|| focused.then(|| at(ConverterTarget::Swap)).flatten().map(|tip| ConverterTip { immediate: true, ..tip }))
    }

    /// Whether a tip must not show now: a press is held in the converter
    /// window, or the window is not the one in front.
    pub fn converter_pressed(&self) -> bool {
        self.is_converter() && (self.pressed.is_some() || !self.active)
    }
}
