//! Which app a window belongs to, as one key, and whether a window is a
//! program's: shared by grouping, bar pins, Start's tiles and "New window". A
//! window's app is its AppUserModelID when it carries one, else the program a
//! Store frame hosts, else its own image path, compared ignoring case, so a
//! web app or a Store app is never "the browser" or "the frame host". A
//! window's relaunch command never changes its group; it only names what a
//! pin of the window runs.

// -- Crate Imports --
use super::model::WindowEntry;

/// The prefix Windows may put on a long image path.
const LONG_PATH_PREFIX: &str = "\\\\?\\";

/// A path as compared: its long-path prefix dropped, forward slashes read as
/// backslashes, lower case.
pub(in crate::app) fn normalized_path(path: &str) -> String {
    let path = path.trim();
    let path = path.strip_prefix(LONG_PATH_PREFIX).unwrap_or(path);
    path.replace('/', "\\").to_lowercase()
}

/// The image path that stands for the window's program: the hosted app's for
/// a Store frame, else the window's own process's.
pub(in crate::app) fn program_path(entry: &WindowEntry) -> &str {
    entry
        .identity
        .as_ref()
        .and_then(|identity| identity.hosted_image_path.as_deref())
        .unwrap_or(&entry.process.image_path)
}

/// The window's AppUserModelID, when it carries one.
pub(in crate::app) fn app_user_model_id(entry: &WindowEntry) -> Option<&str> {
    entry
        .identity
        .as_ref()
        .and_then(|identity| identity.app_user_model_id.as_deref())
}

/// The key a window's app is grouped by.
pub(in crate::app) fn app_key(entry: &WindowEntry) -> String {
    match app_user_model_id(entry) {
        Some(id) => format!("id:{}", id.to_lowercase()),
        None => {
            let path = normalized_path(program_path(entry));
            if path.is_empty() {
                format!("window:{}", entry.bits())
            } else {
                format!("path:{path}")
            }
        }
    }
}

/// File Explorer's program, as a normalized path ends, and the ID Windows
/// keeps its lists under.
pub(super) const EXPLORER: &str = r"\windows\explorer.exe";
pub(super) const EXPLORER_ID: &str = "Microsoft.Windows.Explorer";

/// Whether a window is the program at `path`, already expanded.
pub(in crate::app) fn is_program_window(entry: &WindowEntry, path: &str) -> bool {
    let path = normalized_path(path);
    !path.is_empty() && path == normalized_path(program_path(entry)) && runs_as_program(entry, &path)
}

/// Whether a window of the program at the normalized `path` is that
/// program's own. Explorer's process also runs other apps' windows (Control
/// Panel), so there a window that carries an AppUserModelID of its own is the
/// program's only when it is Explorer's; any other program is a host of every
/// window it runs.
pub(super) fn runs_as_program(entry: &WindowEntry, path: &str) -> bool {
    !path.ends_with(EXPLORER)
        || app_user_model_id(entry).is_none_or(|id| id.eq_ignore_ascii_case(EXPLORER_ID))
}

/// What a command line runs, as far as it can be told.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(in crate::app) enum CommandLine<'command> {
    /// A program alone.
    Program(&'command str),
    /// A program with options after it.
    WithOptions(&'command str),
    /// Nothing, or words that may be one path with spaces or a program with
    /// arguments.
    Unclear,
}

/// Read a command line: a quoted program and what follows it, or an
/// unquoted one. Unquoted, a command that ends in `.exe` is one path, spaces
/// and all; one with switches (`/x`, `-x`) after its `.exe` has options; any
/// other with a space in it is unclear.
pub(in crate::app) fn read_command(command: &str) -> CommandLine<'_> {
    let command = command.trim();
    let (program, rest) = match command.strip_prefix('"') {
        Some(quoted) => quoted.split_once('"').unwrap_or((quoted, "")),
        None if !command.contains(char::is_whitespace) => (command, ""),
        None => match unquoted_program_end(command) {
            Some(end) => command.split_at(end),
            None => return CommandLine::Unclear,
        },
    };
    let (program, rest) = (program.trim(), rest.trim());
    match (program.is_empty(), rest.is_empty()) {
        (true, _) => CommandLine::Unclear,
        (false, true) => CommandLine::Program(program),
        (false, false) if !command.starts_with('"') && !is_switch(rest) => CommandLine::Unclear,
        (false, false) => CommandLine::WithOptions(program),
    }
}

/// Where an unquoted command's program ends: just past the first `.exe`
/// that ends a word.
fn unquoted_program_end(command: &str) -> Option<usize> {
    let lower = command.to_ascii_lowercase();
    lower.match_indices(".exe").map(|(at, _)| at + 4).find(|end| {
        lower[*end..].chars().next().is_none_or(char::is_whitespace)
    })
}

/// Whether `rest` starts with a switch: `/x` or `-x`.
fn is_switch(rest: &str) -> bool {
    rest.starts_with('/') || rest.starts_with('-')
}

/// The program the window's relaunch command runs, when it runs a program
/// alone: the one a pin of the window stands for, as written (`%VAR%`
/// included).
pub(in crate::app) fn relaunch_program(entry: &WindowEntry) -> Option<&str> {
    let command = entry.identity.as_ref()?.relaunch_command.as_deref()?;
    match read_command(command) {
        CommandLine::Program(program) => Some(program),
        CommandLine::WithOptions(_) | CommandLine::Unclear => None,
    }
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::{
        CommandLine, app_key, is_program_window, normalized_path, program_path, read_command, relaunch_program,
    };
    use crate::app::windows::model_tests::entry_of;
    use crate::platform::WindowIdentity;

    #[test]
    fn paths_compare_without_their_prefix_case_or_slash_kind() {
        assert_eq!(
            normalized_path("\\\\?\\C:/Program Files/App.EXE"),
            "c:\\program files\\app.exe"
        );
    }

    #[test]
    fn an_app_id_groups_before_the_program_and_a_frame_groups_by_what_it_hosts() {
        let mut browser = entry_of(1, "C:\\Browser\\browser.exe");
        assert_eq!(app_key(&browser), "path:c:\\browser\\browser.exe");
        browser.identity = Some(WindowIdentity {
            app_user_model_id: Some("Web.App".to_owned()),
            ..WindowIdentity::default()
        });
        assert_eq!(app_key(&browser), "id:web.app");
        let mut frame = entry_of(2, "C:\\Windows\\System32\\ApplicationFrameHost.exe");
        frame.identity = Some(WindowIdentity {
            hosted_image_path: Some("C:\\Apps\\Calc.exe".to_owned()),
            ..WindowIdentity::default()
        });
        assert_eq!(app_key(&frame), "path:c:\\apps\\calc.exe");
        assert!(is_program_window(&frame, "c:\\APPS\\calc.exe"));
    }

    #[test]
    fn a_command_line_gives_its_program_and_says_when_options_follow() {
        let steam = "C:\\Program Files (x86)\\Steam\\steam.exe";
        assert_eq!(read_command(&format!("\"{steam}\"")), CommandLine::Program(steam));
        assert_eq!(read_command(&format!("  \"{steam}\"  ")), CommandLine::Program(steam));
        assert_eq!(
            read_command("\"C:\\Apps\\proxy.exe\" --app-id=abc"),
            CommandLine::WithOptions("C:\\Apps\\proxy.exe")
        );
        assert_eq!(read_command("C:\\Tools\\x.exe -silent"), CommandLine::WithOptions("C:\\Tools\\x.exe"));
        assert_eq!(read_command("C:\\Tools\\x.exe"), CommandLine::Program("C:\\Tools\\x.exe"));
        assert_eq!(read_command("   "), CommandLine::Unclear);
        assert_eq!(read_command("\"\""), CommandLine::Unclear);
    }

    #[test]
    fn an_unquoted_path_with_spaces_is_one_program_and_anything_doubtful_is_unclear() {
        let steam = "C:\\Program Files (x86)\\Steam\\steam.exe";
        assert_eq!(read_command(steam), CommandLine::Program(steam), "never C:\\Program and options");
        assert_eq!(read_command(&format!("{steam} /silent")), CommandLine::WithOptions(steam));
        assert_eq!(read_command("C:\\Program Files\\App\\app.exe extra"), CommandLine::Unclear);
        assert_eq!(read_command("C:\\My Tools\\run.bat now"), CommandLine::Unclear);
        let inner = "C:\\My Apps\\my.exes\\tool.exe";
        assert_eq!(read_command(inner), CommandLine::Program(inner), "an .exe inside a word is no end");
    }

    #[test]
    fn only_a_relaunch_command_without_options_names_the_windows_program() {
        let mut helper = entry_of(3, "C:\\Steam\\bin\\cef\\steamwebhelper.exe");
        assert_eq!(relaunch_program(&helper), None, "no facts yet");
        helper.identity = Some(WindowIdentity {
            app_user_model_id: Some("Valve.Steam.Client".to_owned()),
            relaunch_command: Some("\"C:\\Steam\\steam.exe\"".to_owned()),
            ..WindowIdentity::default()
        });
        assert_eq!(relaunch_program(&helper), Some("C:\\Steam\\steam.exe"));
        assert_eq!(program_path(&helper), "C:\\Steam\\bin\\cef\\steamwebhelper.exe", "grouping and matching keep the process");
        helper.identity = Some(WindowIdentity {
            relaunch_command: Some("\"C:\\Steam\\steam.exe\" -silent".to_owned()),
            ..helper.identity.clone().unwrap_or_default()
        });
        assert_eq!(relaunch_program(&helper), None);
    }
}
