//! Starting a program as the desktop's Explorer would, for a caller whose job
//! lets no process leave it: Explorer is named as the parent, and Windows
//! then takes the job and the account's token from Explorer, never from the
//! caller. The program is named by its own path, not read out of a command
//! line, and the caller learns at once whether it started. Explorer itself
//! runs no code for it, and one that runs elevated cannot be named by a
//! caller that does not, so nothing is elevated this way.

// -- Std Imports --
use std::ffi::{OsStr, OsString};
use std::os::windows::ffi::OsStrExt;
use std::path::Path;

// -- Windows Imports --
use windows::Win32::Foundation::{CloseHandle, ERROR_INVALID_PARAMETER, ERROR_NOT_FOUND, HANDLE, WIN32_ERROR};
use windows::Win32::System::Threading::{
    CREATE_NO_WINDOW, CreateProcessW, DeleteProcThreadAttributeList, EXTENDED_STARTUPINFO_PRESENT,
    InitializeProcThreadAttributeList, LPPROC_THREAD_ATTRIBUTE_LIST, OpenProcess, PROC_THREAD_ATTRIBUTE_PARENT_PROCESS,
    PROCESS_CREATE_PROCESS, PROCESS_INFORMATION, STARTUPINFOEXW, STARTUPINFOW, UpdateProcThreadAttribute,
};
use windows::Win32::UI::WindowsAndMessaging::GetShellWindow;
use windows::core::{Error, PCWSTR, PWSTR};

// -- Crate Imports --
use crate::platform::argument_quoter::quote_arguments;
use crate::platform::foreign::window_process;
use crate::platform::tray::is_explorer_process;

/// Why a start under another parent did not happen, with Windows' error.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum ShellStartRefused {
    /// No Explorer could be named as the parent.
    NoParent(u32),
    /// Windows would not start the program itself.
    Program(u32),
}

/// The Explorer that owns this desktop.
pub(super) fn shell_process() -> Option<u32> {
    // SAFETY: a parameterless query.
    let shell = unsafe { GetShellWindow() };
    window_process(shell.0 as isize).filter(|process| is_explorer_process(*process))
}

/// Start `program` in `folder` with `arguments`, `parent` named as the
/// process it comes from. Returns its process id.
pub(super) fn start_as_child_of(
    parent: Option<u32>,
    program: &Path,
    folder: &Path,
    arguments: &[OsString],
) -> Result<u32, ShellStartRefused> {
    let parent = parent.ok_or(ShellStartRefused::NoParent(ERROR_NOT_FOUND.0))?;
    let mut line = command_line(program, arguments).ok_or(ShellStartRefused::Program(ERROR_INVALID_PARAMETER.0))?;
    let parent = ParentProcess::open(parent).map_err(|error| ShellStartRefused::NoParent(code_of(&error)))?;
    let list = ParentAttribute::naming(&parent).map_err(|error| ShellStartRefused::NoParent(code_of(&error)))?;
    let startup = STARTUPINFOEXW {
        StartupInfo: STARTUPINFOW { cb: size_of::<STARTUPINFOEXW>() as u32, ..Default::default() },
        lpAttributeList: list.list(),
    };
    let (program, folder) = (wide(program.as_os_str()), wide(folder.as_os_str()));
    let mut started = PROCESS_INFORMATION::default();
    // SAFETY: null-terminated names, a writable command line and an extended
    // startup structure whose size and flag say so, all outliving the call;
    // no handle is inherited.
    unsafe {
        CreateProcessW(
            PCWSTR(program.as_ptr()),
            Some(PWSTR(line.as_mut_ptr())),
            None,
            None,
            false,
            EXTENDED_STARTUPINFO_PRESENT | CREATE_NO_WINDOW,
            None,
            PCWSTR(folder.as_ptr()),
            &startup.StartupInfo,
            &mut started,
        )
    }
    .map_err(|error| ShellStartRefused::Program(code_of(&error)))?;
    // SAFETY: the two handles the call just returned, each closed once.
    unsafe {
        let _ = CloseHandle(started.hThread);
        let _ = CloseHandle(started.hProcess);
    }
    Ok(started.dwProcessId)
}

/// The Win32 code of `error`.
fn code_of(error: &Error) -> u32 {
    WIN32_ERROR::from_error(error).map_or(error.code().0 as u32, |code| code.0)
}

fn wide(text: &OsStr) -> Vec<u16> {
    text.encode_wide().chain(Some(0)).collect()
}

/// The command line the program splits back into `arguments`; `None` for one
/// that does not read as text.
fn command_line(program: &Path, arguments: &[OsString]) -> Option<Vec<u16>> {
    let words = std::iter::once(program.as_os_str()).chain(arguments.iter().map(OsString::as_os_str));
    let words: Vec<String> = words.map(|word| word.to_str().map(str::to_owned)).collect::<Option<_>>()?;
    Some(wide(OsStr::new(&quote_arguments(&words))))
}

/// A process open only to be named as a parent, closed on drop.
struct ParentProcess(HANDLE);

impl ParentProcess {
    fn open(process: u32) -> windows::core::Result<ParentProcess> {
        // SAFETY: opens a handle, closed on drop.
        unsafe { OpenProcess(PROCESS_CREATE_PROCESS, false, process) }.map(ParentProcess)
    }
}

impl Drop for ParentProcess {
    fn drop(&mut self) {
        // SAFETY: the handle opened by `open`, closed once.
        unsafe {
            let _ = CloseHandle(self.0);
        }
    }
}

/// A list of one attribute, the parent, which it keeps borrowed.
struct ParentAttribute<'a> {
    /// The list's own memory, as words so it is aligned.
    memory: Vec<usize>,
    _parent: &'a ParentProcess,
}

impl<'a> ParentAttribute<'a> {
    fn naming(parent: &'a ParentProcess) -> windows::core::Result<ParentAttribute<'a>> {
        let mut size = 0;
        // SAFETY: with no list, only the size it needs is written; that call
        // is documented to fail.
        unsafe {
            let _ = InitializeProcThreadAttributeList(None, 1, None, &mut size);
        }
        let mut memory = vec![0usize; size.div_ceil(size_of::<usize>())];
        let list = LPPROC_THREAD_ATTRIBUTE_LIST(memory.as_mut_ptr().cast());
        // SAFETY: memory of the size asked for, which moves with the value
        // but stays where it is.
        unsafe { InitializeProcThreadAttributeList(Some(list), 1, None, &mut size) }?;
        let named = ParentAttribute { memory, _parent: parent };
        // SAFETY: a list made above; the handle it points to is borrowed for
        // as long as the list lives.
        unsafe {
            UpdateProcThreadAttribute(
                named.list(),
                0,
                PROC_THREAD_ATTRIBUTE_PARENT_PROCESS as usize,
                Some((&raw const parent.0).cast()),
                size_of::<HANDLE>(),
                None,
                None,
            )
        }?;
        Ok(named)
    }

    fn list(&self) -> LPPROC_THREAD_ATTRIBUTE_LIST {
        LPPROC_THREAD_ATTRIBUTE_LIST(self.memory.as_ptr().cast_mut().cast())
    }
}

impl Drop for ParentAttribute<'_> {
    fn drop(&mut self) {
        // SAFETY: the list initialized by `naming`, deleted once.
        unsafe { DeleteProcThreadAttributeList(self.list()) }
    }
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::{ShellStartRefused, command_line, start_as_child_of};
    use std::ffi::OsString;
    use std::path::Path;

    #[test]
    fn the_command_line_quotes_the_program_and_each_argument_apart() {
        let arguments = [OsString::from("--finish-uninstall"), OsString::from(r"D:\My Games\Hexway")];
        let line = command_line(Path::new(r"C:\My Files\hexway.exe"), &arguments).expect("text");
        let expected = "\"C:\\My Files\\hexway.exe\" --finish-uninstall \"D:\\My Games\\Hexway\"\0";
        assert_eq!(String::from_utf16_lossy(&line), expected);
    }

    #[test]
    fn a_missing_parent_and_a_missing_program_are_told_apart() {
        let folder = std::env::temp_dir();
        let missing = folder.join(format!("hexway-shell-start-missing-{}.exe", std::process::id()));
        assert_eq!(start_as_child_of(None, &missing, &folder, &[]), Err(ShellStartRefused::NoParent(1168)));
        let own = Some(std::process::id());
        assert_eq!(start_as_child_of(own, &missing, &folder, &[]), Err(ShellStartRefused::Program(2)));
    }
}
