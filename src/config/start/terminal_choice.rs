//! `[start] terminal`: the shell Terminal opens, as a name and never a path,
//! so the choice travels to another PC and each PC finds its own program.
//! Absent means automatic. A token this build does not know (a newer
//! build's shell) reads as automatic and stays in the file as written.

// -- Crate Imports --
use super::names::{StartClass, parse_reference};

/// The shell Terminal opens.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub enum TerminalChoice {
    /// Windows Terminal when this PC has it, else Windows PowerShell.
    #[default]
    Automatic,
    WindowsTerminal,
    /// PowerShell 7 or later.
    PowerShell,
    WindowsPowerShell,
    CommandPrompt,
    GitBash,
    /// The default WSL distribution.
    Wsl,
    /// One of the person's quick commands, by id.
    Command(String),
}

impl TerminalChoice {
    const TOKENS: [(TerminalChoice, &'static str); 7] = [
        (TerminalChoice::Automatic, "automatic"),
        (TerminalChoice::WindowsTerminal, "windows_terminal"),
        (TerminalChoice::PowerShell, "powershell"),
        (TerminalChoice::WindowsPowerShell, "windows_powershell"),
        (TerminalChoice::CommandPrompt, "command_prompt"),
        (TerminalChoice::GitBash, "git_bash"),
        (TerminalChoice::Wsl, "wsl"),
    ];

    /// The value `settings.ini` writes: a shell's token, or the quick
    /// command's record.
    pub fn token(&self) -> String {
        match self {
            TerminalChoice::Command(id) => format!("command.{id}"),
            choice => Self::TOKENS
                .iter()
                .find(|(listed, _)| listed == choice)
                .map_or("automatic", |(_, token)| token)
                .to_owned(),
        }
    }

    pub(in crate::config) fn parse(raw_value: &str) -> Result<TerminalChoice, &'static str> {
        if let Some(id) = parse_reference(raw_value, StartClass::Command) {
            return Ok(TerminalChoice::Command(id));
        }
        Self::TOKENS
            .iter()
            .find(|(_, token)| raw_value.trim().eq_ignore_ascii_case(token))
            .map(|(choice, _)| choice.clone())
            .ok_or(
                "automatic, windows_terminal, powershell, windows_powershell, command_prompt, git_bash, wsl, or command.<id>",
            )
    }
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::TerminalChoice;

    #[test]
    fn a_choice_reads_as_a_name_or_a_quick_command_and_never_as_a_path() {
        assert_eq!(TerminalChoice::parse("Git_Bash"), Ok(TerminalChoice::GitBash));
        assert_eq!(TerminalChoice::parse("command.Shell1"), Ok(TerminalChoice::Command("shell1".to_owned())));
        for unreadable in ["C:\\msys64\\msys2.exe", "cmd", "pwsh", "routine.r1", "command."] {
            assert!(TerminalChoice::parse(unreadable).is_err(), "{unreadable}");
        }
        assert_eq!(TerminalChoice::default(), TerminalChoice::Automatic);
    }

    #[test]
    fn every_choice_writes_the_token_it_reads_back_as() {
        let choices = [
            TerminalChoice::Automatic,
            TerminalChoice::WindowsTerminal,
            TerminalChoice::PowerShell,
            TerminalChoice::WindowsPowerShell,
            TerminalChoice::CommandPrompt,
            TerminalChoice::GitBash,
            TerminalChoice::Wsl,
            TerminalChoice::Command("msys".to_owned()),
        ];
        for choice in choices {
            assert_eq!(TerminalChoice::parse(&choice.token()), Ok(choice.clone()), "{choice:?}");
        }
    }
}
