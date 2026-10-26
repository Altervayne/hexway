//! Terminal and Control Panel from the UI thread: each handed to the
//! launcher worker, which decides as it runs, and what comes back said on the
//! run chip: a launch that failed, Windows PowerShell standing in for a shell
//! this PC lacks, Control Panel turned off by a policy. Declining Windows'
//! administrator prompt is a choice, and says nothing. The settings'
//! Terminal card lists the shells the apps worker last found.

// -- Crate Imports --
use super::AppState;
use super::launch_serve::{BuiltinLaunch, BuiltinResult, LauncherRequest};
use super::run_words::{command_failed, launch_failed};
use crate::app::terminal::{ShellProgram, StoodIn};
use crate::config::{TerminalChoice, TileTarget};
use crate::locale::{TemplateKey, TextKey};
use crate::platform::{DetectedShells, LaunchOutcome, WINDOWS_TERMINAL_APPS};
use crate::ui::copy::{Phrase, builtin_name};
use crate::ui::{QuickAction, ShellLine, StartRun, TerminalModel};

/// The code a cancelled administrator prompt fails with.
const CANCELLED: u32 = 1223;

const STOOD_IN: TemplateKey<1> = TemplateKey::new("run.terminal_stood_in", ["shell"]);
const COMMAND_STOOD_IN: TemplateKey<1> = TemplateKey::new("run.terminal_command_stood_in", ["command"]);
const TURNED_OFF: TextKey = TextKey::new("run.turned_off");

/// The Terminal card's lines and the one chosen: the shells this PC has, in
/// the order Windows lists them (Windows PowerShell always, being part of
/// Windows), the one chosen kept when this PC lacks it, marked gone only
/// once the shells are known (`shells` is `None` until the apps worker's
/// first snapshot).
fn shell_lines(
    shells: Option<&DetectedShells>,
    terminal_app: bool,
    choice: &TerminalChoice,
    name: &dyn Fn(ShellProgram) -> String,
) -> (Vec<ShellLine>, Option<usize>) {
    let known = shells.is_some();
    let shells = shells.cloned().unwrap_or_default();
    let found = [
        (TerminalChoice::WindowsTerminal, ShellProgram::WindowsTerminal, shells.terminal_alias.is_some() || terminal_app),
        (TerminalChoice::PowerShell, ShellProgram::PowerShell, shells.powershell.is_some()),
        (TerminalChoice::WindowsPowerShell, ShellProgram::WindowsPowerShell, true),
        (TerminalChoice::CommandPrompt, ShellProgram::CommandPrompt, shells.command_prompt.is_some() && !shells.command_prompt_off),
        (TerminalChoice::GitBash, ShellProgram::GitBash, shells.git_bash.is_some()),
        (TerminalChoice::Wsl, ShellProgram::Wsl, !shells.wsl.is_empty()),
    ];
    let line = |choice: &TerminalChoice, shell: ShellProgram, gone: bool| ShellLine {
        choice: choice.clone(),
        name: name(shell),
        gone,
    };
    let mut lines: Vec<ShellLine> = found
        .iter()
        .filter(|(_, _, present)| *present)
        .map(|(choice, shell, _)| line(choice, *shell, false))
        .collect();
    let wanted = match choice {
        TerminalChoice::Automatic if found[0].2 => Some(TerminalChoice::WindowsTerminal),
        TerminalChoice::Automatic => Some(TerminalChoice::WindowsPowerShell),
        TerminalChoice::Command(_) => None,
        choice => Some(choice.clone()),
    };
    let mut chosen = wanted.as_ref().and_then(|wanted| lines.iter().position(|line| line.choice == *wanted));
    if let (Some(wanted), None) = (&wanted, chosen) {
        if let Some((choice, shell, _)) = found.iter().find(|(choice, _, _)| choice == wanted) {
            lines.push(line(choice, *shell, known));
            chosen = Some(lines.len() - 1);
        }
    }
    (lines, chosen)
}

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
        self.open_shell(self.settings.effective.start_terminal.clone(), elevated);
    }

    /// Open the shell `choice` names, as Terminal does, as administrator when
    /// `elevated`.
    pub(super) fn open_shell(&mut self, choice: TerminalChoice, elevated: bool) {
        let launch = BuiltinLaunch::Terminal {
            choice,
            elevated,
            terminal_app: self.terminal_app(),
        };
        let token = if elevated { "terminal_admin" } else { "terminal" };
        self.send_builtin(token, launch);
    }

    /// Windows Terminal's app, when the apps list holds it.
    fn terminal_app(&self) -> Option<String> {
        self.apps
            .list()
            .iter()
            .find(|app| WINDOWS_TERMINAL_APPS.iter().any(|known| app.parsing_name.eq_ignore_ascii_case(known)))
            .map(|app| app.parsing_name.clone())
    }

    /// Whether Windows Terminal is on this PC, its alias or its app, so the
    /// automatic choice opens it.
    pub(super) fn windows_terminal_installed(&self) -> bool {
        self.apps.shells.as_ref().is_some_and(|shells| shells.terminal_alias.is_some()) || self.terminal_app().is_some()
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

    /// The Terminal card: the shells the apps worker last found, and the
    /// quick command chosen as the terminal.
    pub(super) fn terminal_model(&self) -> TerminalModel {
        let catalog = self.catalog();
        let terminal_app = self
            .apps
            .list()
            .iter()
            .any(|app| WINDOWS_TERMINAL_APPS.iter().any(|known| app.parsing_name.eq_ignore_ascii_case(known)));
        let choice = &self.settings.effective.start_terminal;
        let name = |shell: ShellProgram| catalog.text(shell_name(shell)).to_owned();
        let (lines, chosen) = shell_lines(self.apps.shells.as_ref(), terminal_app, choice, &name);
        let custom = match choice {
            TerminalChoice::Command(id) => Some((format!("command.{id}"), self.terminal_command_name())),
            _ => None,
        };
        TerminalModel { lines, chosen, custom }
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

#[cfg(test)]
mod tests {
    use super::shell_lines;
    use crate::config::TerminalChoice;
    use crate::platform::DetectedShells;

    #[test]
    fn a_chosen_shell_is_marked_gone_only_once_the_shells_are_known() {
        let name = |shell| format!("{shell:?}");
        let (lines, chosen) = shell_lines(None, false, &TerminalChoice::GitBash, &name);
        let line = &lines[chosen.expect("the choice is listed")];
        assert_eq!((&line.choice, line.gone), (&TerminalChoice::GitBash, false), "not known yet: never gone");
        let known = DetectedShells::default();
        let (lines, chosen) = shell_lines(Some(&known), false, &TerminalChoice::GitBash, &name);
        assert!(lines[chosen.expect("kept")].gone, "known and missing: gone");
        let found = DetectedShells { git_bash: Some("bash.exe".to_owned()), ..DetectedShells::default() };
        let (lines, chosen) = shell_lines(Some(&found), false, &TerminalChoice::GitBash, &name);
        assert!(!lines[chosen.expect("listed")].gone);
    }
}
