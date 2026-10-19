//! Terminal and Control Panel from the UI thread: each handed to the
//! launcher worker, which decides as it runs, and what comes back said on the
//! run chip: a launch that failed, Windows PowerShell standing in for a shell
//! this PC lacks, Control Panel turned off by a policy. Declining Windows'
//! administrator prompt is a choice, and says nothing.

// -- Crate Imports --
use super::AppState;
use super::launch_serve::{BuiltinLaunch, BuiltinResult, LauncherRequest};
use super::run_words::{command_failed, launch_failed};
use crate::app::terminal::{ShellProgram, StoodIn};
use crate::config::{TerminalChoice, TileTarget};
use crate::locale::{TemplateKey, TextKey};
use crate::platform::{LaunchOutcome, WINDOWS_TERMINAL_APPS};
use crate::ui::copy::{Phrase, builtin_name};
use crate::ui::{QuickAction, StartRun};

/// The code a cancelled administrator prompt fails with.
const CANCELLED: u32 = 1223;

const STOOD_IN: TemplateKey<1> = TemplateKey::new("run.terminal_stood_in", ["shell"]);
const COMMAND_STOOD_IN: TemplateKey<1> = TemplateKey::new("run.terminal_command_stood_in", ["command"]);
const TURNED_OFF: TextKey = TextKey::new("run.turned_off");

/// A shell as Windows names it.
fn shell_name(shell: ShellProgram) -> TextKey {
    match shell {
        ShellProgram::WindowsTerminal => TextKey::new("terminal.windows_terminal"),
        ShellProgram::PowerShell => TextKey::new("terminal.powershell"),
        ShellProgram::WindowsPowerShell => TextKey::new("terminal.windows_powershell"),
        ShellProgram::CommandPrompt => TextKey::new("terminal.command_prompt"),
        ShellProgram::GitBash => TextKey::new("terminal.git_bash"),
        ShellProgram::Wsl => TextKey::new("terminal.wsl"),
    }
}

impl AppState {
    /// Open the shell `[start] terminal` names, as administrator when
    /// `elevated`.
    pub(super) fn open_terminal(&mut self, elevated: bool) {
        let terminal_app = self
            .apps
            .list()
            .iter()
            .find(|app| WINDOWS_TERMINAL_APPS.iter().any(|known| app.parsing_name.eq_ignore_ascii_case(known)))
            .map(|app| app.parsing_name.clone());
        let launch = BuiltinLaunch::Terminal {
            choice: self.settings.effective.start_terminal.clone(),
            elevated,
            terminal_app,
        };
        let token = if elevated { "terminal_admin" } else { "terminal" };
        self.send_builtin(token, launch);
    }

    /// Terminal set to one of the person's quick commands runs that command
    /// from Start, where the ask any command has can show; any other run
    /// stays as it is. Anywhere else, Windows PowerShell stands in for it,
    /// and the run chip says so.
    pub(super) fn terminal_command(&self, run: StartRun) -> StartRun {
        let (StartRun::Quick(QuickAction::Terminal), TerminalChoice::Command(id)) =
            (&run, &self.settings.effective.start_terminal)
        else {
            return run;
        };
        let records = self.settings.session.store().start();
        match records.commands().iter().find(|command| command.id == *id) {
            Some(command) => StartRun::Command {
                target: TileTarget::Command(id.clone()),
                label: command.name.clone(),
            },
            None => run,
        }
    }

    /// The name of the quick command chosen as the terminal, or its record
    /// when it is gone.
    fn terminal_command_name(&self) -> String {
        let TerminalChoice::Command(id) = &self.settings.effective.start_terminal else {
            return String::new();
        };
        let records = self.settings.session.store().start();
        match records.commands().iter().find(|command| command.id == *id) {
            Some(command) => command.name.clone(),
            None => format!("command.{id}"),
        }
    }

    /// Open Control Panel, unless a policy turns it off.
    pub(super) fn open_control_panel(&mut self) {
        self.send_builtin("control_panel", BuiltinLaunch::ControlPanel);
    }

    fn send_builtin(&mut self, token: &str, launch: BuiltinLaunch) {
        let label = builtin_name(token).map_or_else(|| token.to_owned(), |name| self.catalog().text(name).to_owned());
        let sent = self
            .workers
            .launcher
            .as_ref()
            .is_some_and(|launcher| launcher.worker.request(LauncherRequest::Builtin { label, launch }));
        if !sent {
            eprintln!("hexway: the launcher is not running; nothing was opened");
        }
    }

    /// What the worker made of a Terminal or Control Panel run.
    pub(super) fn on_builtin_result(&mut self, label: &str, result: BuiltinResult) {
        let name = Phrase::verbatim(label);
        let (outcome, stands_in_for) = match result {
            BuiltinResult::TurnedOff => return self.say_on_chip(name, Phrase::new(TURNED_OFF)),
            BuiltinResult::Launched { outcome, stands_in_for } => (outcome, stands_in_for),
        };
        match outcome {
            LaunchOutcome::Launched { process_id } => {
                self.note_launched_process(process_id);
                let line = match stands_in_for {
                    Some(StoodIn::Shell(shell)) => {
                        Phrase::new(STOOD_IN).with_phrase("shell", Phrase::new(shell_name(shell)))
                    }
                    Some(StoodIn::QuickCommand) => Phrase::new(COMMAND_STOOD_IN).with("command", self.terminal_command_name()),
                    None => return,
                };
                self.say_on_chip(name, line);
            }
            LaunchOutcome::Failed { code: CANCELLED } => {}
            LaunchOutcome::Failed { code } => {
                self.say_on_chip(name, command_failed(label, launch_failed(label, code)));
            }
        }
    }
}
