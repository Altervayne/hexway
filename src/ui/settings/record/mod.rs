//! The editor window: the settings window's parts holding one routine,
//! quick command or hive, with no rail, no search and no Back. Its caption
//! names the record and its kind; a header band holds the record's name and
//! the one thing that tries it now; a foot band the status line and Done.
//! A routine or quick command not written yet is written on its first real
//! change, and Undo past that change hands the window back to it unwritten.
//! A record that leaves the file leaves one line and Close. Esc cancels the
//! innermost thing open and never closes the window.

// Submodules.
mod record_frame;
mod record_input;
mod record_layout;
mod record_parts_draw;

// -- Crate Imports --
use super::SettingsView;
use super::copy;
use super::editor::{DraftKind, EditorRow, EditorRun, RecordOpen, RecordRequest, record_name, template_of};
use super::geometry::RECORD_SIZE;
use super::history::{History, Step};
use super::pages::Page;
use super::rows::RowId;
use super::target::Target;
use crate::config::BarStyle;
use crate::locale::Catalog;
use crate::ui::settings::editor::hive_editor::open_hive;
use crate::ui::settings::model::SettingsModel;

pub(in crate::ui) use record_layout::lay_out_record;

impl SettingsView {
    /// An editor window's view over `model`, holding what `request` names;
    /// `first_open` when it is the first editor opened since Hexway started.
    pub fn record_window(
        model: SettingsModel,
        style: BarStyle,
        catalog: &'static Catalog,
        (request, first_open): (RecordRequest, bool),
    ) -> SettingsView {
        let mut view = SettingsView::new(model, style, catalog);
        view.size = RECORD_SIZE;
        view.show_record(request, first_open);
        view
    }

    /// Hold `request`'s record from now on, from its top, with nothing open
    /// or being made: a record swapped in leaves the one before as closing
    /// would.
    pub fn show_record(&mut self, request: RecordRequest, first_open: bool) {
        self.page = Page::Record;
        self.history = History::new(Step::page(Page::Record, None));
        self.scroll = 0.0;
        self.field = None;
        self.confirm = None;
        self.note = None;
        self.swap = None;
        self.status = None;
        self.pending_row = None;
        self.focus = None;
        let view = &mut self.model.editor.view;
        *view = Default::default();
        view.first_open = first_open;
        view.window = Some(request.open.clone());
        view.pin_page = request.pin_page;
        view.to_side = request.to_side;
        view.for_terminal = request.for_terminal;
        let rename = request.rename_member;
        match request.open {
            RecordOpen::Record(section) => {
                view.selected = Some(section);
                if let Some(index) = request.step {
                    self.open_step(index);
                }
                // The first step row takes the focus, never the name, so a
                // stray key never renames the routine.
                if self.model.editor.step(0).is_some() {
                    self.focus = Some(Target::StepRow(request.step.unwrap_or(0)));
                }
            }
            RecordOpen::Hive(id) => {
                view.hive = Some(id);
                // Reached from a window's "Name in": its member's name field opens.
                let hive = super::editor::hive_editor::open_hive(&self.model);
                let at = rename.and_then(|member| hive?.members.iter().position(|known| known.id == member));
                if let Some(index) = at {
                    let _ = self.begin_member_rename(index);
                }
            }
            RecordOpen::NewRoutine => {
                let _ = self.begin_field(Some(RowId::Editor(EditorRow::Name)));
            }
            RecordOpen::NewCommand => {
                view.draft = Some(DraftKind::Command(0));
                let _ = self.begin_field(Some(RowId::Editor(EditorRow::Draft)));
            }
        }
    }

    /// The step at `index` shows open, its row in view: the step a paused
    /// run waits on.
    fn open_step(&mut self, index: usize) {
        let Some(step) = self.model.editor.step(index) else {
            return;
        };
        let template = template_of(step.keys.value("zone"));
        let section = step.keys.section.clone();
        let view = &mut self.model.editor.view;
        view.expanded = Some(section);
        view.stage_template = template;
        self.pending_row = Some(RowId::Editor(EditorRow::Step(index)));
    }

    /// The routine run its model holds, as its rows show it.
    pub fn editor_run(&self) -> Option<&EditorRun> {
        self.model.editor.run.as_ref()
    }

    /// What the editor window holds, when this view is one.
    pub fn record_open(&self) -> Option<&RecordOpen> {
        self.model.editor.view.window.as_ref().filter(|_| self.page == Page::Record)
    }

    /// The record's name, as the header says it.
    pub(in crate::ui) fn record_title_name(&self) -> String {
        match self.record_open() {
            Some(RecordOpen::Hive(_)) => open_hive(&self.model).map(|hive| hive.name.clone()).unwrap_or_default(),
            _ => record_name(&self.model.editor, self.catalog),
        }
    }

    /// The window's title: the record's name and its kind.
    pub fn window_title(&self) -> String {
        let name = self.record_title_name();
        let caption = match self.record_open() {
            Some(RecordOpen::Hive(_)) => copy::CAPTION_HIVE,
            Some(open) if open.is_routine() => copy::CAPTION_ROUTINE,
            _ => copy::CAPTION_COMMAND,
        };
        self.catalog.fill(caption, [&name])
    }

    /// The routine or quick command `section` was written from this window,
    /// or its record opens here: the window holds it from now on.
    pub fn open_record(&mut self, section: &str) {
        if self.page != Page::Record {
            return;
        }
        let view = &mut self.model.editor.view;
        if view.window.as_ref().is_some_and(RecordOpen::is_new) {
            view.made = Some(section.to_owned());
        }
        view.window = Some(RecordOpen::Record(section.to_owned()));
        view.selected = Some(section.to_owned());
        view.gone = false;
        view.expanded = None;
        view.draft = None;
        view.kind_change = None;
        view.capturing = None;
        view.insert_after = None;
        view.after_chips = None;
    }

    /// A step just written: it shows open, its row in view.
    pub fn expand_step(&mut self, section: &str) {
        let editor = &self.model.editor;
        let Some(index) = editor
            .open_routine()
            .and_then(|routine| routine.steps.iter().position(|step| step.keys.section == section))
        else {
            return;
        };
        self.model.editor.view.expanded = Some(section.to_owned());
        self.focus = Some(Target::StepRow(index));
        self.pending_row = Some(RowId::Editor(EditorRow::Step(index)));
    }

    /// Follow a fresh model: a record gone from the file is said; a routine
    /// or command this window wrote, gone by Undo past its writing, is new
    /// again, and brought back by Redo, held again.
    pub(in crate::ui) fn follow_record(&mut self) {
        let Some(open) = self.record_open().cloned() else {
            return;
        };
        match open {
            RecordOpen::Record(section) => {
                let exists = self.model.editor.items().any(|item| item.section == section);
                let view = &mut self.model.editor.view;
                if exists {
                    view.gone = false;
                    view.selected = Some(section);
                } else if view.made.as_deref() == Some(section.as_str()) {
                    let open = if section.starts_with("routine.") { RecordOpen::NewRoutine } else { RecordOpen::NewCommand };
                    let request = RecordRequest {
                        pin_page: view.pin_page,
                        to_side: view.to_side,
                        for_terminal: view.for_terminal,
                        ..RecordRequest::of(open)
                    };
                    self.show_record(request, false);
                    // Redo may bring it back.
                    self.model.editor.view.made = Some(section);
                } else {
                    view.gone = true;
                    self.field = None;
                    self.confirm = None;
                }
            }
            RecordOpen::Hive(id) => {
                let gone = !self.model.hives.iter().any(|hive| hive.id == id);
                let view = &mut self.model.editor.view;
                view.gone = gone;
                view.hive = Some(id);
                self.follow_member_rename();
            }
            RecordOpen::NewRoutine | RecordOpen::NewCommand => {
                let made = self.model.editor.view.made.clone();
                if let Some(section) = made.filter(|made| self.model.editor.items().any(|item| item.section == *made)) {
                    self.field = None;
                    self.open_record(&section);
                }
            }
        }
    }
}
