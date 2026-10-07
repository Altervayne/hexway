//! Start's input and what its outcomes do: platform keys and pointer events
//! translated into Start's vocabulary, folded in, and the outcome acted on. A
//! run starts with Start's close fade, not after it: the launched app cannot
//! appear sooner, so the fade costs nothing. Clipboard work and results from
//! the workers arrive here too.

// -- Crate Imports --
use super::AppState;
use crate::config::{TileTarget, launcher_named};
use crate::platform::{
    Key, KeyEvent, LaunchRequest, MouseButton, MouseEvent, PathPresence, copy_text, paste_text,
};
use crate::ui::{
    StartAction, StartButton, StartKey, StartKeyEvent, StartOutcome, StartPointerEvent, StartRun,
    TileStatus, WidgetAction,
};

impl AppState {
    /// A key reached Start.
    pub(super) fn on_start_key(&mut self, event: KeyEvent) {
        let event = match event {
            KeyEvent::Character(character) => StartKeyEvent::Character(character),
            KeyEvent::Pressed {
                key,
                modifiers,
                repeat,
            } => match start_key(key) {
                Some(key) => StartKeyEvent::Pressed {
                    key,
                    shift: modifiers.shift,
                    repeat,
                },
                None => return,
            },
            KeyEvent::Released { key } => match start_key(key) {
                Some(key) => StartKeyEvent::Released(key),
                None => return,
            },
        };
        let outcome = self.start.start.on_key(event);
        self.act_on_start_outcome(outcome);
    }

    /// A pointer event reached Start.
    pub(super) fn on_start_mouse_input(&mut self, event: MouseEvent) {
        let local = |position| self.start.surface.to_bar_local(position);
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
            } => StartPointerEvent::Pressed {
                position: local(position),
                button: button(pressed),
            },
            MouseEvent::Released {
                button: released,
                position,
            } => StartPointerEvent::Released {
                position: local(position),
                button: button(released),
            },
            MouseEvent::Wheel { delta, .. } => StartPointerEvent::Wheel { delta },
            MouseEvent::CaptureLost => StartPointerEvent::CaptureLost,
        };
        let outcome = self.start.start.on_pointer(event);
        self.act_on_start_outcome(outcome);
    }

    /// Repaint, rearm, and run what an outcome asks.
    pub(super) fn act_on_start_outcome(&mut self, outcome: StartOutcome) {
        if outcome.redraw {
            self.start.handle.invalidate_all();
        }
        self.arm_start_deadline(outcome.deadline);
        match outcome.action {
            StartAction::None => {}
            StartAction::Close => self.close_start(true),
            StartAction::Run(run) => {
                self.close_start(true);
                self.run_from_start(run);
            }
            StartAction::Paste => self.paste_into_start(),
            StartAction::CannotRun(label) => eprintln!(
                "hexway: {label} is a quick command or a routine; this build does not run them yet"
            ),
        }
    }

    fn run_from_start(&mut self, run: StartRun) {
        match run {
            StartRun::Quick(action) => self.dispatch_action(WidgetAction::RunQuickAction(action)),
            StartRun::Copy(text) => {
                let owner = self.start.handle;
                let scheduled = self.host.handle().run_outside_handler(move || {
                    if let Err(error) = copy_text(owner, &text) {
                        eprintln!("hexway: the answer could not be copied: {error}");
                    }
                });
                if let Err(error) = scheduled {
                    eprintln!("hexway: the answer could not be copied: {error}");
                }
            }
            StartRun::Open { target, label } => {
                let request = match &target {
                    TileTarget::App(parsing_name) => {
                        LaunchRequest::open(format!("shell:AppsFolder\\{parsing_name}"))
                    }
                    TileTarget::Path(path) | TileTarget::Url(path) => {
                        LaunchRequest::open(path.clone())
                    }
                    TileTarget::Launcher(section) => {
                        match launcher_named(&self.settings.effective.launcher.entries, section) {
                            Some(entry) => LaunchRequest::open(entry.target.clone()),
                            None => return,
                        }
                    }
                    TileTarget::Builtin(_) | TileTarget::Command(_) | TileTarget::Routine(_) => {
                        return;
                    }
                };
                self.request_launch(&label, request);
            }
        }
    }

    /// Read the clipboard outside the handler (its owner may be asked to render
    /// it), then hand the text to Start through the work-results signal.
    fn paste_into_start(&mut self) {
        let owner = self.start.handle;
        let slot = std::rc::Rc::clone(&self.pasted_text);
        let poster = self.host.handle().worker_poster();
        let scheduled = self.host.handle().run_outside_handler(move || {
            if let Some(text) = paste_text(owner) {
                *slot.borrow_mut() = Some(text);
                let _ = poster.post_signal(crate::platform::SystemEvent::WorkResultsReady);
            }
        });
        if let Err(error) = scheduled {
            eprintln!("hexway: the clipboard could not be read: {error}");
        }
    }

    /// Take everything the workers and the clipboard left for the UI thread.
    pub(super) fn drain_work_results(&mut self) {
        self.drain_launcher_outcomes();
        let pasted = self.pasted_text.borrow_mut().take();
        if let Some(text) = pasted {
            if self.start.visible && !self.start.closing {
                let outcome = self.start.start.paste(&text);
                self.act_on_start_outcome(outcome);
            }
        }
    }

    /// Mark the path tiles whose target is gone.
    pub(super) fn apply_path_probes(&mut self, results: Vec<(String, PathPresence)>) {
        let statuses = results
            .into_iter()
            .filter_map(|(path, presence)| match presence {
                PathPresence::Missing => Some((path, TileStatus::Missing)),
                PathPresence::DriveUnavailable => Some((path, TileStatus::DriveUnavailable)),
                PathPresence::Present | PathPresence::Unknown => None,
            })
            .collect();
        if self.start.start.set_statuses(statuses) && self.start.visible {
            self.start.handle.invalidate_all();
        }
    }
}

/// A platform command key in Start's vocabulary. Of the Ctrl+letter chords,
/// only Ctrl+A and Ctrl+V mean anything to Start.
fn start_key(key: Key) -> Option<StartKey> {
    let key = match key {
        Key::Escape => StartKey::Escape,
        Key::Enter => StartKey::Enter,
        Key::ArrowUp => StartKey::Up,
        Key::ArrowDown => StartKey::Down,
        Key::ArrowLeft => StartKey::Left,
        Key::ArrowRight => StartKey::Right,
        Key::Home => StartKey::Home,
        Key::End => StartKey::End,
        Key::PageUp => StartKey::PageUp,
        Key::PageDown => StartKey::PageDown,
        Key::Tab => StartKey::Tab,
        Key::Backspace => StartKey::Backspace,
        Key::Delete => StartKey::Delete,
        Key::Letter('A') => StartKey::SelectAll,
        Key::Letter('V') => StartKey::Paste,
        Key::Letter(_) => return None,
    };
    Some(key)
}
