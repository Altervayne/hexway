//! The settings window's input and what its outcomes do: platform keys and
//! pointer events in the vocabulary Start and the window share, a recorded
//! shortcut's raw keys, and each action carried out: a change committed, the
//! history walked, a caption command posted, something opened, Quit.

// -- Std Imports --
use std::time::Instant;

// -- Crate Imports --
use super::AppState;
use super::settings_window::offered_undo;
use super::start_input::{key_modifiers, pointer_modifiers, start_key};
use super::start_lifecycle::StartSource;
use crate::config::{BackupPin, SettingKey, StoreOperation, reset_operation};
use crate::platform::{
    KeyEvent, KeyModifiers, LaunchRequest, MouseButton, MouseEvent, PointerKind, RawKey,
    SystemCommand,
};
use crate::ui::copy::Phrase;
use crate::ui::settings_copy as copy;
use crate::ui::{
    CaptionCommand, ChordKey, ChordKeyEvent, QuickAction, SettingsAction, SettingsOutcome,
    StartButton, StartKeyEvent, StartPointerEvent, WidgetAction,
};

impl AppState {
    /// A key reached the settings window.
    pub(super) fn on_settings_key(&mut self, event: KeyEvent) {
        let now = Instant::now();
        if let KeyEvent::Captured(captured) = event {
            let chord_key = ChordKeyEvent {
                key: chord_key(captured.key),
                control: captured.modifiers.control,
                alt: captured.modifiers.alt,
                shift: captured.modifiers.shift,
                windows: captured.windows,
                released: captured.released,
            };
            self.with_settings_view(|view| view.on_chord_key(chord_key));
            return;
        }
        let event = match event {
            KeyEvent::Character(character) => StartKeyEvent::Character(character),
            KeyEvent::Pressed {
                key,
                modifiers,
                repeat,
            } => match start_key(key, modifiers) {
                Some(key) => StartKeyEvent::Pressed {
                    key,
                    modifiers: key_modifiers(modifiers),
                    repeat,
                },
                None => return,
            },
            KeyEvent::Released { key } => match start_key(key, KeyModifiers::default()) {
                Some(key) => StartKeyEvent::Released(key),
                None => return,
            },
            KeyEvent::Captured(_) => return,
        };
        self.with_settings_view(|view| view.on_key(event, now));
    }

    /// A pointer event reached the settings window.
    pub(super) fn on_settings_mouse_input(&mut self, event: MouseEvent) {
        let Some(instance) = self.settings_app.instance.as_ref() else {
            return;
        };
        let local = |position| instance.surface.to_bar_local(position);
        let button = |button| match button {
            MouseButton::Left => StartButton::Primary,
            MouseButton::Middle => StartButton::Middle,
            MouseButton::Right => StartButton::Secondary,
        };
        let event = match event {
            MouseEvent::Moved { position } => StartPointerEvent::Moved {
                position: local(position),
            },
            MouseEvent::Exited => StartPointerEvent::Exited,
            MouseEvent::Pressed {
                button: pressed,
                position,
                modifiers,
                kind,
            } => StartPointerEvent::Pressed {
                position: local(position),
                button: button(pressed),
                modifiers: pointer_modifiers(modifiers),
                touch: kind != PointerKind::Mouse,
            },
            MouseEvent::Released {
                button: released,
                position,
                modifiers,
            } => StartPointerEvent::Released {
                position: local(position),
                button: button(released),
                modifiers: pointer_modifiers(modifiers),
            },
            MouseEvent::Wheel {
                delta, modifiers, ..
            } => StartPointerEvent::Wheel {
                delta,
                control: modifiers.control,
            },
            MouseEvent::CaptureLost => StartPointerEvent::CaptureLost,
        };
        let now = Instant::now();
        self.with_settings_view(|view| view.on_pointer(event, now));
    }

    /// Draw, and do what an outcome asks.
    pub(super) fn act_on_settings_outcome(&mut self, outcome: SettingsOutcome) {
        if outcome.redraw {
            if let Some(instance) = &self.settings_app.instance {
                instance.handle.invalidate_all();
            }
        }
        match outcome.action {
            SettingsAction::None => {}
            SettingsAction::Commit {
                label,
                edits,
                coalesce,
                announce,
            } => {
                let operations = edits.iter().map(|edit| edit.operation()).collect();
                let serial = self.commit_settings_change(label.clone(), operations, coalesce, None);
                if let Some(serial) = offered_undo(serial, announce) {
                    let line = Phrase::new(copy::STEP_DONE).with_phrase("step", label);
                    self.announce_with_undo(line, serial);
                }
            }
            SettingsAction::Reset { label, key } => {
                self.commit_settings_change(label, vec![reset_operation(key)], None, None);
            }
            SettingsAction::ResetPage(page) => {
                let operations = page.keys().into_iter().map(reset_operation).collect();
                let label = Phrase::new(copy::STEP_RESET_PAGE).with_copy("page", page.name());
                self.commit_settings_change(label, operations, None, None);
            }
            SettingsAction::ResetAll => {
                // Every key but the calendar files, and every bar record; screens stay.
                let bars = self.settings.session.store().bars().iter().map(|bar| {
                    StoreOperation::RemoveRecord {
                        section: format!("bar.{}", bar.id),
                    }
                });
                let operations = SettingKey::ALL
                    .into_iter()
                    .filter(|key| !matches!(key, SettingKey::CalendarFile(_)))
                    .map(reset_operation)
                    .chain(bars)
                    .collect();
                let label = Phrase::new(copy::STEP_RESET_ALL);
                self.commit_settings_change(label, operations, None, Some(BackupPin::BeforeReset));
            }
            SettingsAction::Undo => self.walk_settings_history(true),
            SettingsAction::Redo => self.walk_settings_history(false),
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
            SettingsAction::OpenConfigFile => self.open_config_file(),
            SettingsAction::OpenPath(path) => {
                self.request_launch("the folder", LaunchRequest::open(path));
            }
            SettingsAction::OpenWindowsTaskbarSettings => {
                self.request_launch(
                    "Taskbar settings",
                    LaunchRequest::open("ms-settings:taskbar"),
                );
            }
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
            other => self.act_on_setup_action(other),
        }
    }

    /// A caption button's command, posted so its sizes are delivered.
    fn post_caption_command(&mut self, command: CaptionCommand) {
        let Some(instance) = &self.settings_app.instance else {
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

/// A raw key as a recorded shortcut reads it.
fn chord_key(key: RawKey) -> ChordKey {
    match key {
        RawKey::Modifier => ChordKey::Modifier,
        RawKey::Letter(code) => ChordKey::Letter(code),
        RawKey::Digit(code) => ChordKey::Digit(code),
        RawKey::Function(number) => ChordKey::Function(number),
        RawKey::Space => ChordKey::Space,
        RawKey::Escape => ChordKey::Escape,
        RawKey::Tab => ChordKey::Tab,
        RawKey::Command => ChordKey::Command,
        RawKey::Other => ChordKey::Other,
    }
}
