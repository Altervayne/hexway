//! The settings window's pointer input and what its outcomes do: pointer
//! events in the vocabulary Start and the window share, and each action
//! carried out: a change committed, the history walked, a caption command
//! posted, something opened, Quit.

// -- Std Imports --
use std::time::Instant;

// -- Crate Imports --
use super::AppState;
use super::settings_lifecycle::SettingsOpening;
use super::settings_window::offered_undo;
use super::start_lifecycle::StartSource;
use crate::app::input_words::start_pointer_event;
use crate::app::settings_writer::WriterCommand;
use crate::app::uninstall::installed_program;
use crate::config::{BackupPin, SettingKey, StoreOperation, UNINSTALL_ARGUMENT, reset_operations};
use crate::platform::{LaunchRequest, MouseEvent, SystemCommand, WindowHandle};
use crate::ui::copy::Phrase;
use crate::ui::settings_copy as copy;
use crate::ui::{CaptionCommand, QuickAction, RunAnswer, RunChipAction, SettingsAction, SettingsOutcome, WidgetAction};

impl AppState {
    /// A pointer event reached the settings window or the editor window.
    pub(super) fn on_settings_mouse_input(&mut self, window: WindowHandle, event: MouseEvent) {
        let Some(pane) = self.settings_app.pane_of(window) else {
            return;
        };
        self.settings_app.acting = pane;
        let Some(instance) = self.settings_app.pane(pane) else {
            return;
        };
        let event = start_pointer_event(event, |position| instance.surface.to_bar_local(position));
        let now = Instant::now();
        self.with_settings_view(|view| view.on_pointer(event, now));
    }

    /// Draw the window acting, and do what an outcome asks.
    pub(super) fn act_on_settings_outcome(&mut self, outcome: SettingsOutcome) {
        if outcome.redraw {
            if let Some(instance) = self.settings_app.acting_mut() {
                instance.handle.invalidate_all();
            }
        }
        let hive = self.acting_on_hive();
        match outcome.action {
            SettingsAction::Undo if hive => self.undo_hive_edit(),
            SettingsAction::UndoStep(serial) if hive => {
                self.walk_bar_history(serial);
                self.refresh_settings_window();
            }
            SettingsAction::Redo if hive => {}
            SettingsAction::OpenRecord(request) => {
                let asking = self.settings_app.acting_mut().map(|instance| instance.handle);
                let opening = asking.map_or(SettingsOpening::Requested, SettingsOpening::FromWindow);
                self.open_record_window(request, opening);
            }
            SettingsAction::CloseRecord => self.close_record_window(),
            SettingsAction::RunAnswer(answer) => self.answer_run(match answer {
                RunAnswer::Retry => RunChipAction::Retry,
                RunAnswer::Skip => RunChipAction::Skip,
                RunAnswer::Stop => RunChipAction::Stop,
            }),
            SettingsAction::None => {}
            SettingsAction::Commit {
                label,
                edits,
                coalesce,
                announce,
            } => {
                let operations = edits.iter().flat_map(crate::config::Edit::operations).collect();
                let serial = self.commit_settings_change(label.clone(), operations, coalesce, None);
                if let Some(serial) = offered_undo(serial, announce) {
                    let line = Phrase::new(copy::STEP_DONE).with_phrase("step", label);
                    self.announce_with_undo(line, serial);
                }
            }
            SettingsAction::Reset { label, key } => {
                self.commit_settings_change(label, reset_operations(key), None, None);
            }
            SettingsAction::ResetPage(page) => {
                let operations = page.keys().into_iter().flat_map(reset_operations).collect();
                let label = Phrase::new(copy::STEP_RESET_PAGE).with_copy("page", page.name());
                self.commit_settings_change(label, operations, None, None);
            }
            SettingsAction::ResetAll => {
                // Every key but those it keeps, and every bar record; screens stay.
                let bars = self.settings.session.store().bars().iter().map(|bar| {
                    StoreOperation::RemoveRecord {
                        section: format!("bar.{}", bar.id),
                    }
                });
                let operations = SettingKey::ALL
                    .into_iter()
                    .filter(|key| !key.kept_by_reset_all())
                    .flat_map(reset_operations)
                    .chain(bars)
                    .collect();
                self.bring_taskbar_back(crate::app::takeover::WayBack::ResetAll);
                let label = Phrase::new(copy::STEP_RESET_ALL);
                self.commit_settings_change(label, operations, None, Some(BackupPin::BeforeReset));
            }
            SettingsAction::Undo => self.walk_newest_step(true),
            SettingsAction::Redo => self.walk_newest_step(false),
            SettingsAction::ScreenTool { label, operation, coalesce } => {
                // Before the change, whose own refusal is the one to stay said.
                self.note_win_v_operation(&operation);
                self.commit_hexpick_change(label, vec![operation], coalesce);
            }
            SettingsAction::Colour(action) => self.act_on_colour(action),
            SettingsAction::Converter(action) => self.act_on_converter(action),
            SettingsAction::ModulesHistory(action) => self.act_on_modules_history(action),
            SettingsAction::Update(act) => self.act_on_update(act),
            SettingsAction::UndoStep(serial) => self.undo_settings_step(serial),
            SettingsAction::Caption(command) => self.post_caption_command(command),
            SettingsAction::OpenStart => self.open_start(StartSource::Hotkey),
            SettingsAction::EditStartLayout => {
                self.open_start(StartSource::Hotkey);
                if self.start.visible {
                    let outcome = self.start.start.enter_edit_mode();
                    self.act_on_start_outcome(outcome);
                }
            }
            SettingsAction::OpenAccountPicker => {
                self.open_start(StartSource::Hotkey);
                if self.start.visible {
                    let outcome = self.start.start.pick_account_picture();
                    self.act_on_start_outcome(outcome);
                }
            }
            SettingsAction::OpenConfigFile => self.open_config_file(),
            SettingsAction::OpenUninstaller => open_uninstaller(),
            SettingsAction::OpenPath(path) => {
                self.request_launch("the folder", LaunchRequest::open(path));
            }
            SettingsAction::OpenTextFile(path) => {
                let notepad = LaunchRequest::open(r"%SystemRoot%\System32\notepad.exe");
                self.request_launch("the licence file", LaunchRequest { arguments: vec![path], ..notepad });
            }
            SettingsAction::OpenWindowsPage(page) => self.request_launch(page, LaunchRequest::open(page)),
            SettingsAction::OpenModulesHistory => self.open_modules_history(),
            SettingsAction::KeepModulesList { closed } => self.keep_modules_list(closed),
            SettingsAction::Quit => self.quit_hexway(),
            SettingsAction::CaptureStarted => self.begin_shortcut_capture(),
            SettingsAction::CaptureEnded => self.stop_shortcut_capture(),
            SettingsAction::Chord { target, chord } => {
                self.stop_shortcut_capture();
                self.apply_recorded_chord(target, chord);
            }
            SettingsAction::TakeChord { target, chord } => self.take_chord(target, chord),
            SettingsAction::ClearHotkey(target) => self.clear_hotkey(target),
            SettingsAction::TryStartHotkey => self.open_start(StartSource::Hotkey),
            SettingsAction::ScreenEdit {
                device_name,
                edit,
                label,
                coalesce,
            } => self.commit_screen_edit(&device_name, edit, label, coalesce),
            SettingsAction::EdgeEverywhere(edge) => self.put_edge_everywhere(edge),
            SettingsAction::ForgetScreen(record) => self.forget_remembered_screen(&record),
            SettingsAction::IdentifyScreens => self.identify_screens(),
            SettingsAction::KeepChange => self.keep_guarded(),
            SettingsAction::RevertChange => self.revert_guarded(),
            SettingsAction::CopyText(text) => {
                if let Some(owner) = self.settings_app.acting_mut().map(|instance| instance.handle) {
                    self.copy_to_clipboard(owner, text);
                }
            }
            SettingsAction::Paste => {
                if let Some(owner) = self.settings_app.acting_mut().map(|instance| instance.handle) {
                    self.paste_from_clipboard(owner, super::start_input::PasteTarget::Settings);
                }
            }
            other => self.act_on_setup_action(other),
        }
    }

    /// Keep in `state.ini` how the person left the modules' list in the rail.
    fn keep_modules_list(&mut self, closed: bool) {
        self.screens.state.modules_list_closed = closed;
        match (&self.workers.settings_writer, &self.screens.state_path) {
            (Some(writer), Some(path)) => {
                let _ = writer.command_sender().send(WriterCommand::ModulesFold(path.clone(), closed));
            }
            _ => eprintln!("hexway: state.ini is not saved; the modules' list in Settings opens as before next time"),
        }
    }

    /// A caption button's command, posted so its sizes are delivered.
    fn post_caption_command(&mut self, command: CaptionCommand) {
        let Some(instance) = self.settings_app.acting_mut() else {
            return;
        };
        let handle = instance.handle;
        let system = match command {
            CaptionCommand::Minimize => SystemCommand::Minimize,
            CaptionCommand::Maximize if handle.is_maximized() => SystemCommand::Restore,
            CaptionCommand::Maximize => SystemCommand::Maximize,
            CaptionCommand::Close => SystemCommand::Close,
        };
        handle.post_system_command(system);
    }

    /// Open `config.ini` in the person's editor, or its folder when there is
    /// no `config.ini`: Hexway never makes one.
    fn open_config_file(&mut self) {
        if self.settings.config_file_bytes.is_some() {
            self.dispatch_action(WidgetAction::RunQuickAction(QuickAction::OpenHexwayConfig));
            return;
        }
        let folder = crate::config::default_config_path()
            .and_then(|path| path.parent().map(std::path::Path::to_path_buf));
        if let Some(folder) = folder {
            let folder = folder.to_string_lossy().into_owned();
            self.request_launch("the settings folder", LaunchRequest::open(folder));
        }
    }
}

/// Start the installed program's uninstaller. It asks the person first, and
/// asks this Hexway to quit only once they confirm there.
fn open_uninstaller() {
    let Some(program) = installed_program() else {
        return;
    };
    if let Err(error) = std::process::Command::new(&program).arg(UNINSTALL_ARGUMENT).spawn() {
        eprintln!("hexway: the uninstaller did not start: {error}");
    }
}
