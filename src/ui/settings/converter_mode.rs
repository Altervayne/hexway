//! The converter window as a mode of the settings view: the same frame,
//! title bar, hover, press, focus and caret, with the converter's body in
//! place of the rail and the page. Its title bar has no maximize and no Back:
//! Keep on top, Minimize and Close. What a control asks of the application
//! goes out as an action, since the clipboard and the window's place among
//! the others are the application's. Its keys and pointer are in
//! `converter_input`.

// -- Std Imports --
use std::time::Instant;

// -- Crate Imports --
use super::geometry::{Regions, TITLE_HEIGHT};
use super::outcome::{SettingsAction, SettingsOutcome};
use super::target::Target;
use super::{Page, SettingsView};
use crate::config::BarStyle;
use crate::locale::Catalog;
use crate::render::theme::Palette;
use crate::render::{Error as RenderError, LogicalRect, LogicalSize, RenderContext};
use crate::ui::converter::{
    CONVERTER_SIZE, CONVERTER_TITLE, ConverterMemory, ConverterModel, ConverterState, ConverterTarget, Scene, Side,
    draw_converter_body,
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
        view.size = CONVERTER_SIZE;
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

    /// What the converter remembers for the session, for its next window.
    pub fn converter_memory(&self) -> Option<ConverterMemory> {
        self.converter.as_ref().map(|state| state.model.memory().clone())
    }

    /// Show what an answer in Start hands over, the From field focused with
    /// its text selected. Reports whether the window changed.
    pub fn converter_prefill(&mut self, prefill: &Prefill) -> bool {
        let catalog = self.catalog;
        let Some(state) = self.converter.as_mut() else {
            return false;
        };
        if !state.model.prefill(prefill, catalog) {
            return false;
        }
        state.clear_search();
        state.rail.reveal();
        self.focus = Some(Target::Converter(ConverterTarget::Field(Side::From)));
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
        self.draw_fixed_title(context, palette, regions.title, (&SWAP, catalog.text(CONVERTER_TITLE)), pin)?;
        let Some(state) = self.converter.as_mut() else {
            return Ok(());
        };
        state.model.refresh(catalog);
        let as_converter = |target: Option<Target>| match target {
            Some(Target::Converter(converter)) => Some(converter),
            _ => None,
        };
        let scene = Scene {
            state,
            catalog,
            palette,
            style: self.style,
            hover: as_converter(self.hover),
            pressed: as_converter(self.pressed),
            focus: as_converter(self.focus),
            focus_visible: self.focus_visible,
            copied: state.shows_copied(Instant::now()),
            scroll: self.text_pointer.scroll(),
            size: self.size,
        };
        let drawn = draw_converter_body(context, &scene)?;
        state.layouts = drawn.layouts;
        state.rail.settle(drawn.rail.0, drawn.rail.1);
        self.caret = drawn.caret;
        self.hits.extend(drawn.hits.into_iter().map(|(bounds, target)| (bounds, Target::Converter(target))));
        Ok(())
    }

    /// What activating a control of the converter window does.
    pub(super) fn converter_activate(&mut self, target: ConverterTarget, began: Instant) -> SettingsOutcome {
        let catalog = self.catalog;
        if let ConverterTarget::Category(_) | ConverterTarget::Hit(_) | ConverterTarget::SearchClear = target {
            return self.converter_rail_activate(target);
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
                    SettingsOutcome::action(SettingsAction::Converter(ConverterAction::Copy(text)))
                }
                None => SettingsOutcome::unchanged(),
            },
            // A field, the search box, the rail and a unit button take the
            // focus at the press; the arrows step a unit button's unit.
            ConverterTarget::Field(_) | ConverterTarget::Unit(_) | ConverterTarget::Search | ConverterTarget::Rail => {
                SettingsOutcome::unchanged()
            }
            ConverterTarget::Category(_) | ConverterTarget::Hit(_) | ConverterTarget::SearchClear => SettingsOutcome::unchanged(),
        }
    }
}
