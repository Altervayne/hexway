//! What the window's ways around answer: the title bar's Back, the rail, the
//! header's parent page, a door row, the link a reason or a card's condition
//! ends with, the trial's Keep on the status line, and a search result. A
//! result is a step after the results themselves, so Back returns to the
//! query with that result focused; it lands on its row's first control, or
//! on what reveals the row, the status line saying what that takes. What leads
//! to the page of a module not added leads to the module's card.

// -- Std Imports --
use std::time::Instant;

// -- Crate Imports --
use super::SettingsView;
use super::copy;
use super::history::Step;
use super::modules_page::MODULES;
use super::outcome::{SettingsAction, SettingsOutcome};
use super::page_words::row_label;
use super::pages::Page;
use super::pictures::preset_stop;
use super::row_rule::revealer;
use super::rows::{Control, RowId, spec_of};
use super::shortcut_list::ListGroup;
use super::taskbar_page::TaskbarAction;
use super::target::Target;
use crate::ui::copy::Phrase;

impl SettingsView {
    /// Activate a way around; `None` for any other target.
    pub(in crate::ui) fn navigation_activate(&mut self, target: Target) -> Option<SettingsOutcome> {
        let page = match target {
            Target::Back if !self.can_go_back() => return Some(SettingsOutcome::unchanged()),
            Target::Back => return Some(self.go_back()),
            Target::TrialKeep => return Some(SettingsOutcome::action(SettingsAction::Taskbar(TaskbarAction::Keep))),
            Target::Result(index) => return Some(self.open_result(index)),
            Target::Fold(_) => return Some(self.toggle_modules_list()),
            Target::Nav(page) | Target::Crumb(page) | Target::Link(_, page) => page,
            Target::Button(row) => match spec_of(row)?.control {
                // A record's door opens its own window, never a page here.
                Control::Door(Page::Record) => return None,
                Control::Door(page) => page,
                _ => return None,
            },
            _ => return None,
        };
        if let Some(module) = self.model.modules.missing(page) {
            return Some(self.show_module_card(module));
        }
        let focus = match target {
            Target::Nav(_) => Some(Target::Nav(page)),
            _ => None,
        };
        let outcome = self.navigate(page, focus).unwrap_or(SettingsOutcome::redraw(true));
        // A link that names its row scrolls to it where the page has it: the
        // shortcut list's group.
        if let Target::Link(row, to) = target {
            if to == Page::Keyboard {
                self.model.shortcuts.view = Default::default();
            }
            self.pending_row = Some(row);
        }
        Some(outcome)
    }

    /// Show the Keyboard page scrolled to the shortcut of the screen tool
    /// whose bar's link asked: Hexspan's, Hexpick's, or Hexsnap's line.
    pub fn go_to_tool_shortcuts(&mut self, tool: ListGroup) {
        let snap = || self.model.shortcuts.lines.iter().position(|line| line.group == ListGroup::Hexsnap);
        let row = match tool {
            ListGroup::Hexpick => RowId::PickHotkey,
            ListGroup::Hexsnap => snap().map_or(RowId::MeasureHotkey, RowId::Shortcut),
            _ => RowId::MeasureHotkey,
        };
        self.activate(Target::Link(row, Page::Keyboard), Instant::now());
    }

    /// Go to a search result: its row's home page, scrolled to the row, or to
    /// what reveals it, the focus on its first control.
    fn open_result(&mut self, index: usize) -> SettingsOutcome {
        let Some(hit) = self.search_hits.get(index).cloned() else {
            return SettingsOutcome::unchanged();
        };
        let query = self.search.text().trim().to_owned();
        self.focus = Some(Target::Result(index));
        let at_results = Step {
            query: query.clone(),
            scroll: self.scroll,
            screen: self.selected.clone(),
            ..Step::page(self.page, Some(Target::Result(index)))
        };
        if self.history.current().query.trim() == query {
            *self.history.current_mut() = at_results;
        } else {
            self.keep_step();
            self.history.push(at_results);
        }
        if let Some(module) = self.model.modules.missing(hit.page) {
            return self.show_module_card(module);
        }
        let revealed = revealer(&self.model, self.selected_screen(), hit.spec.id);
        let row = revealed.as_ref().map_or(hit.spec.id, |by| by.row);
        let focus = spec_of(row).and_then(|spec| self.first_stop(row, spec.control));
        let _ = self.navigate(hit.page, focus);
        self.pending_row = Some(row);
        self.landing = Some(row);
        self.focus_visible = focus.is_some();
        if let Some(condition) = revealed.and_then(|by| by.condition) {
            let label = row_label(&hit.spec, self.catalog).unwrap_or_default();
            // The condition goes on mid-sentence.
            let condition = condition.render(self.catalog);
            let mut letters = condition.chars();
            let first = letters.next().map(|first| first.to_lowercase().to_string()).unwrap_or_default();
            let condition = first + letters.as_str();
            let words = Phrase::new(copy::REVEALED_STATUS).with("label", label).with("condition", condition);
            self.announce(words, None, Instant::now());
        }
        SettingsOutcome::redraw(true)
    }

    /// The first place the focus rests on row `row`, by its control; `None`
    /// for one only the frame drawing it knows (`search_landing`).
    fn first_stop(&self, row: RowId, control: Control) -> Option<Target> {
        Some(match control {
            Control::Switch | Control::Checkbox => Target::Toggle(row),
            Control::Pictures(_) if row == RowId::Preset => Target::Segment(row, preset_stop(&self.model)),
            Control::Pictures(_) | Control::PictureKeys(_) | Control::Segmented(_) | Control::Toggles(_) | Control::AccountLayouts | Control::DockRooms => Target::Segment(row, self.chosen(row).unwrap_or(0)),
            Control::Button(_) | Control::Confirm(_) | Control::Door(_) => Target::Button(row),
            Control::Hotkey => Target::HotkeyChange(row),
            Control::HexField | Control::TextField => Target::Field(row),
            Control::ModuleCards => Target::ModuleButton(MODULES[0]),
            _ => return None,
        })
    }
}
