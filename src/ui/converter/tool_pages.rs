//! The rail's Tools pages in the window: which one shows in place of the unit
//! page, the Colour page's colour and the Number bases page's number, and what
//! the window does with them: choosing a page, what an answer in Start opens
//! them on, editing a row and the code a row copies. The pages keep their
//! state while another page shows, for as long as the window is open.

// -- Crate Imports --
use super::bases_model::BasesModel;
use super::colour_model::ColourModel;
use super::rail_rows::{RailRow, Tool};
use super::window::{ConverterState, ConverterTarget};
use crate::locale::Catalog;
use crate::render::theme::Colour;
use crate::ui::controls::TextEdit;
use crate::ui::start::Prefill;

/// The Tools pages' state.
#[derive(Clone, Debug, Default, PartialEq)]
pub(in crate::ui) struct ToolPages {
    shown: Option<Tool>,
    colour: ColourModel,
    bases: BasesModel,
}

impl ToolPages {
    /// The page showing in place of the unit page, if one does.
    pub(in crate::ui) fn shown(&self) -> Option<Tool> {
        self.shown
    }

    pub(in crate::ui) fn colour(&self) -> &ColourModel {
        &self.colour
    }

    pub(in crate::ui) fn bases(&self) -> &BasesModel {
        &self.bases
    }

    /// Go back to the unit page. Reports whether a page was showing.
    pub(super) fn leave(&mut self) -> bool {
        self.shown.take().is_some()
    }

    /// The number of rows the page showing has; none for the unit page.
    pub(in crate::ui) fn row_count(&self) -> usize {
        match self.shown {
            Some(Tool::Colour) => super::colour_model::ColourRow::ALL.len(),
            Some(Tool::Bases) => BasesModel::count(),
            None => 0,
        }
    }
}

impl ConverterState {
    /// The row of the rail that is the page showing.
    pub(super) fn place(&self) -> RailRow {
        match self.tools.shown {
            Some(tool) => RailRow::Tool(tool),
            None => RailRow::Category(self.model.category()),
        }
    }

    /// Show `tool`'s page. Reports whether the page changed.
    pub(in crate::ui) fn select_tool(&mut self, tool: Tool) -> bool {
        self.rail.reveal();
        self.picker = None;
        let changed = self.tools.shown != Some(tool);
        self.tools.shown = Some(tool);
        changed
    }

    /// Show what an answer in Start hands over: a unit conversion on the unit
    /// page, a colour on the Colour page, a whole number on the Number bases
    /// page. Reports whether the window changed.
    pub(in crate::ui) fn apply_prefill(&mut self, prefill: &Prefill, catalog: &Catalog) -> bool {
        match prefill {
            Prefill::Unit { .. } => {
                let changed = self.model.prefill(prefill, catalog);
                if changed {
                    self.tools.leave();
                }
                changed
            }
            Prefill::Colour { rgb, alpha } => {
                self.tools.colour = ColourModel::showing(Colour { rgb: *rgb, alpha: *alpha });
                self.select_tool(Tool::Colour);
                true
            }
            Prefill::Bases { value, .. } => {
                self.tools.bases = BasesModel::showing(*value);
                self.select_tool(Tool::Bases);
                true
            }
        }
    }

    /// The control that takes the focus when a page opens or a search ends:
    /// From's field on the unit page, the first row of a Tools page.
    pub(in crate::ui) fn entry_stop(&self) -> ConverterTarget {
        match self.tools.shown {
            Some(_) => ConverterTarget::Row(0),
            None => ConverterTarget::Field(super::model::Side::From),
        }
    }

    /// The row the focus lands on after an answer opened the window: the one
    /// the number was typed in on the Number bases page, else the first.
    pub(in crate::ui) fn prefill_stop(&self, prefill: &Prefill) -> ConverterTarget {
        match prefill {
            Prefill::Bases { base, .. } => {
                ConverterTarget::Row(BasesModel::row_of(*base).unwrap_or_default())
            }
            _ => self.entry_stop(),
        }
    }

    /// Edit row `at` of the page showing with `apply`. Reports whether
    /// anything the row draws changed.
    pub(in crate::ui) fn edit_row(&mut self, at: usize, apply: impl FnOnce(&mut TextEdit) -> bool) -> bool {
        if at >= self.tools.row_count() {
            return false;
        }
        match self.tools.shown {
            Some(Tool::Colour) => self.tools.colour.edit(at, apply),
            Some(Tool::Bases) => self.tools.bases.edit(at, apply),
            None => false,
        }
    }

    /// The code row `at` of the page showing copies; `None` while the row has
    /// nothing to copy.
    pub(in crate::ui) fn row_code(&self, at: usize) -> Option<String> {
        if at >= self.tools.row_count() {
            return None;
        }
        match self.tools.shown {
            Some(Tool::Colour) => self.tools.colour.code(at),
            Some(Tool::Bases) => self.tools.bases.code(at),
            None => None,
        }
    }
}
