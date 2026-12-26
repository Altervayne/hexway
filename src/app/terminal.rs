//! What Terminal opens, decided at the moment it runs from the shells this PC
//! has: the chosen shell's own program, launched the way Explorer launches
//! it, so Windows' own default terminal picks the window. Automatic is
//! Windows Terminal, else Windows PowerShell. A chosen shell this PC lacks
//! (or one a policy turns off), and a quick command chosen as the terminal
//! that cannot run where it is asked, open Windows PowerShell instead, and
//! say so. Every shell but Windows Terminal starts in the profile folder, so
//! Hexway's own folder never shows in a shell; WSL starts in the Linux home.
//! Never elevated unless asked: Windows asks first.

// -- Crate Imports --
use crate::config::TerminalChoice;
use crate::platform::{DetectedShells, LaunchRequest, LaunchWindow};

/// A shell Terminal can open.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(in crate::app) enum ShellProgram {
    WindowsTerminal,
    PowerShell,
    WindowsPowerShell,
    CommandPrompt,
    GitBash,
    Wsl,
}

/// What Windows PowerShell opened in place of.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(in crate::app) enum StoodIn {
    /// A chosen shell this PC lacks, or one a policy turns off.
    Shell(ShellProgram),
    /// A quick command chosen as the terminal that cannot run here: gone,
    /// asked for as administrator, or run where its ask cannot show.
    QuickCommand,
}

/// What one Terminal run launches, and what it stands in for when the
/// choice cannot open.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(in crate::app) struct TerminalLaunch {
    pub(in crate::app) request: LaunchRequest,
    pub(in crate::app) stands_in_for: Option<StoodIn>,
}

/// The program Windows PowerShell is, wherever detection looked.
const WINDOWS_POWERSHELL: &str = "%SystemRoot%\\System32\\WindowsPowerShell\\v1.0\\powershell.exe";
const WSL_PROGRAM: &str = "%SystemRoot%\\System32\\wsl.exe";
const PROFILE: &str = "%USERPROFILE%";

/// The launch Terminal makes for `choice` with `shells`; `terminal_app` is
/// Windows Terminal's app when the apps list holds it, opened when its alias
/// is off. A quick command chosen as the terminal is run by its own route
/// from Start; reaching here, Windows PowerShell stands in for it.
pub(in crate::app) fn terminal_launch(
    choice: &TerminalChoice,
    shells: &DetectedShells,
    terminal_app: Option<&str>,
    elevated: bool,
) -> TerminalLaunch {
    let window = if elevated { LaunchWindow::Elevated } else { LaunchWindow::Normal };
    let stand_in = |stands_in_for| TerminalLaunch {
        request: LaunchRequest {
            window,
            ..in_profile(WINDOWS_POWERSHELL, Vec::new())
        },
        stands_in_for: Some(stands_in_for),
    };
    let wanted = match choice {
        TerminalChoice::Command(_) => return stand_in(StoodIn::QuickCommand),
        TerminalChoice::Automatic => {
            let has_terminal = shells.terminal_alias.is_some() || terminal_app.is_some();
            if has_terminal { ShellProgram::WindowsTerminal } else { ShellProgram::WindowsPowerShell }
        }
        TerminalChoice::WindowsTerminal => ShellProgram::WindowsTerminal,
        TerminalChoice::PowerShell => ShellProgram::PowerShell,
        TerminalChoice::WindowsPowerShell => ShellProgram::WindowsPowerShell,
        TerminalChoice::CommandPrompt => ShellProgram::CommandPrompt,
        TerminalChoice::GitBash => ShellProgram::GitBash,
        TerminalChoice::Wsl => ShellProgram::Wsl,
    };
    match shell_request(wanted, shells, terminal_app) {
        Some(mut request) => {
            request.window = window;
            TerminalLaunch {
                request,
                stands_in_for: None,
            }
        }
        None => stand_in(StoodIn::Shell(wanted)),
    }
}

/// The request that opens `shell`, or `None` when this PC lacks it.
fn shell_request(shell: ShellProgram, shells: &DetectedShells, terminal_app: Option<&str>) -> Option<LaunchRequest> {
    let found = |path: &Option<String>| path.as_deref().map(|path| in_profile(path, Vec::new()));
    match shell {
        // Windows Terminal starts where its own profile says.
        ShellProgram::WindowsTerminal => match (&shells.terminal_alias, terminal_app) {
            (Some(alias), _) => Some(LaunchRequest::open(alias.clone())),
            (None, Some(app)) => Some(LaunchRequest::open(format!("shell:AppsFolder\\{app}"))),
            (None, None) => None,
        },
        ShellProgram::PowerShell => found(&shells.powershell),
        // Windows PowerShell is part of Windows: its path is kept even when
        // detection missed it.
        ShellProgram::WindowsPowerShell => Some(found(&shells.windows_powershell).unwrap_or_else(|| in_profile(WINDOWS_POWERSHELL, Vec::new()))),
        ShellProgram::CommandPrompt if shells.command_prompt_off => None,
        ShellProgram::CommandPrompt => found(&shells.command_prompt),
        ShellProgram::GitBash => shells
            .git_bash
            .as_deref()
            .map(|bash| in_profile(bash, vec!["--login".to_owned(), "-i".to_owned()])),
        ShellProgram::Wsl => shells.wsl.first().map(|distribution| {
            let arguments = ["-d", distribution, "--cd", "~"].map(str::to_owned).to_vec();
            in_profile(WSL_PROGRAM, arguments)
        }),
    }
}

/// `program` with `arguments`, started in the profile folder.
fn in_profile(program: &str, arguments: Vec<String>) -> LaunchRequest {
    LaunchRequest {
        target: program.to_owned(),
        arguments,
        verbatim_arguments: false,
        directory: Some(PROFILE.to_owned()),
        window: LaunchWindow::Normal,
        literal: false,
    }
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::{ShellProgram, StoodIn, terminal_launch};
    use crate::config::TerminalChoice;
    use crate::platform::{DetectedShells, LaunchWindow};

    const ALIAS: &str = "C:\\Users\\Lena\\AppData\\Local\\Microsoft\\WindowsApps\\wt.exe";

    fn this_pc() -> DetectedShells {
        DetectedShells {
            terminal_alias: Some(ALIAS.to_owned()),
            powershell: None,
            windows_powershell: Some("C:\\Windows\\System32\\WindowsPowerShell\\v1.0\\powershell.exe".to_owned()),
            command_prompt: Some("C:\\Windows\\System32\\cmd.exe".to_owned()),
            command_prompt_off: false,
            git_bash: Some("D:\\Program Files\\Git\\bin\\bash.exe".to_owned()),
            wsl: vec!["Ubuntu".to_owned(), "Debian".to_owned()],
        }
    }

    #[test]
    fn automatic_opens_windows_terminal_else_windows_powershell() {
        let launch = terminal_launch(&TerminalChoice::Automatic, &this_pc(), None, false);
        assert_eq!(launch.request.target, ALIAS);
        assert_eq!(launch.request.directory, None, "Windows Terminal's profile picks the folder");
        assert_eq!(launch.stands_in_for, None);
        let bare = DetectedShells::default();
        let launch = terminal_launch(&TerminalChoice::Automatic, &bare, None, false);
        assert!(launch.request.target.ends_with("powershell.exe"));
        assert_eq!(launch.stands_in_for, None, "automatic stands in for nothing");
        let packaged = terminal_launch(&TerminalChoice::Automatic, &bare, Some("Microsoft.WindowsTerminal_8wekyb3d8bbwe!App"), false);
        assert_eq!(packaged.request.target, "shell:AppsFolder\\Microsoft.WindowsTerminal_8wekyb3d8bbwe!App");
    }

    #[test]
    fn each_shell_opens_its_own_program_in_the_profile_folder() {
        let shells = this_pc();
        let bash = terminal_launch(&TerminalChoice::GitBash, &shells, None, false).request;
        assert_eq!(bash.target, "D:\\Program Files\\Git\\bin\\bash.exe");
        assert_eq!(bash.arguments, ["--login", "-i"]);
        assert_eq!(bash.directory.as_deref(), Some("%USERPROFILE%"));
        let wsl = terminal_launch(&TerminalChoice::Wsl, &shells, None, false).request;
        assert!(wsl.target.ends_with("System32\\wsl.exe"));
        assert_eq!(wsl.arguments, ["-d", "Ubuntu", "--cd", "~"], "the default distribution, in its home");
        let prompt = terminal_launch(&TerminalChoice::CommandPrompt, &shells, None, false).request;
        assert_eq!(prompt.target, "C:\\Windows\\System32\\cmd.exe");
        for choice in [TerminalChoice::GitBash, TerminalChoice::Wsl, TerminalChoice::CommandPrompt] {
            let request = terminal_launch(&choice, &shells, None, false).request;
            assert_eq!(request.window, LaunchWindow::Normal, "never a console of Hexway's own");
        }
    }

    #[test]
    fn a_shell_this_pc_lacks_opens_windows_powershell_and_says_which_it_stands_in_for() {
        let mut shells = this_pc();
        let launch = terminal_launch(&TerminalChoice::PowerShell, &shells, None, false);
        assert!(launch.request.target.ends_with("WindowsPowerShell\\v1.0\\powershell.exe"));
        assert_eq!(launch.stands_in_for, Some(StoodIn::Shell(ShellProgram::PowerShell)));
        shells.command_prompt_off = true;
        let turned_off = terminal_launch(&TerminalChoice::CommandPrompt, &shells, None, false);
        assert_eq!(turned_off.stands_in_for, Some(StoodIn::Shell(ShellProgram::CommandPrompt)));
        shells.wsl.clear();
        let wsl = terminal_launch(&TerminalChoice::Wsl, &shells, None, false);
        assert_eq!(wsl.stands_in_for, Some(StoodIn::Shell(ShellProgram::Wsl)));
    }

    #[test]
    fn a_quick_command_that_cannot_run_here_has_windows_powershell_stand_in_and_say_so() {
        let shells = this_pc();
        for elevated in [false, true] {
            let launch = terminal_launch(&TerminalChoice::Command("msys".to_owned()), &shells, None, elevated);
            assert!(launch.request.target.ends_with("WindowsPowerShell\\v1.0\\powershell.exe"));
            assert_eq!(launch.stands_in_for, Some(StoodIn::QuickCommand));
            let window = if elevated { LaunchWindow::Elevated } else { LaunchWindow::Normal };
            assert_eq!(launch.request.window, window);
        }
    }

    #[test]
    fn as_administrator_the_same_shell_goes_through_windows_own_prompt() {
        let shells = this_pc();
        for choice in [TerminalChoice::Automatic, TerminalChoice::GitBash, TerminalChoice::PowerShell] {
            let launch = terminal_launch(&choice, &shells, None, true);
            assert_eq!(launch.request.window, LaunchWindow::Elevated, "{choice:?}");
        }
    }
}
