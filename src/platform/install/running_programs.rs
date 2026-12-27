//! The processes that run from a program file, in every session: what no
//! window of this one tells of. A snapshot lists them all, whoever they run
//! for; the path of one is read through a query that this account's own
//! processes allow, so one that keeps it back is said by its name alone, and
//! a snapshot Windows refuses is never taken for an empty one.

// -- Std Imports --
use std::path::PathBuf;

// -- Windows Imports --
use windows::Win32::Foundation::CloseHandle;
use windows::Win32::System::Diagnostics::ToolHelp::{
    CreateToolhelp32Snapshot, PROCESSENTRY32W, Process32FirstW, Process32NextW, TH32CS_SNAPPROCESS,
};
use windows::Win32::System::RemoteDesktop::ProcessIdToSessionId;

// -- Crate Imports --
use crate::platform::foreign::process_facts;

/// A process, by the program it runs from.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ProgramProcess {
    /// The name of the program's file.
    pub name: String,
    /// The program's file, in full, as Windows names it; none when Windows
    /// keeps it back.
    pub program: Option<PathBuf>,
    /// It runs in the session of this process.
    pub here: bool,
}

/// The processes whose program is called one of `names`, in any case, but for
/// this one; `None` when Windows does not list them.
pub fn processes_named(names: &[&str]) -> Option<Vec<ProgramProcess>> {
    let own_session = session_of(std::process::id());
    let seen = |(id, name): (u32, String)| {
        let path = process_facts(id).image_path;
        let session = session_of(id);
        let here = session.is_none() || own_session.is_none() || session == own_session;
        ProgramProcess { name, program: (!path.is_empty()).then(|| path.into()), here }
    };
    Some(ids_named(names)?.into_iter().map(seen).collect())
}

/// The id and the name of each process [`processes_named`] tells of.
fn ids_named(names: &[&str]) -> Option<Vec<(u32, String)>> {
    // SAFETY: a snapshot of the processes alone, closed below, once.
    let snapshot = unsafe { CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0) }.ok()?;
    let mut entry = PROCESSENTRY32W { dwSize: size_of::<PROCESSENTRY32W>() as u32, ..Default::default() };
    let own = std::process::id();
    let mut found = Vec::new();
    // SAFETY: the open snapshot, and an entry that states its size.
    let mut read = unsafe { Process32FirstW(snapshot, &mut entry) };
    let listed = read.is_ok();
    while read.is_ok() {
        let length = entry.szExeFile.iter().position(|unit| *unit == 0).unwrap_or(entry.szExeFile.len());
        let name = String::from_utf16_lossy(&entry.szExeFile[..length]);
        if entry.th32ProcessID != own && names.iter().any(|wanted| wanted.eq_ignore_ascii_case(&name)) {
            found.push((entry.th32ProcessID, name));
        }
        // SAFETY: as above.
        read = unsafe { Process32NextW(snapshot, &mut entry) };
    }
    // SAFETY: the snapshot made above, closed once.
    let _ = unsafe { CloseHandle(snapshot) };
    // This process alone always makes one entry.
    listed.then_some(found)
}

/// The session the process `id` runs in.
fn session_of(id: u32) -> Option<u32> {
    let mut session = 0;
    // SAFETY: an id, and a number written by the call.
    unsafe { ProcessIdToSessionId(id, &mut session) }.is_ok().then_some(session)
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::{ids_named, processes_named};

    #[test]
    fn a_running_program_is_found_by_its_path_and_never_this_process() {
        // A child that waits on its input, ended by closing it.
        let mut child = std::process::Command::new("cmd")
            .args(["/d", "/k"])
            .stdin(std::process::Stdio::piped())
            .stdout(std::process::Stdio::null())
            .spawn()
            .expect("cmd runs");
        let found = processes_named(&["CMD.exe"]).expect("listed");
        drop(child.stdin.take());
        child.wait().expect("ended");
        let is_cmd = |path: &std::path::Path| path.file_name().is_some_and(|name| name.eq_ignore_ascii_case("cmd.exe"));
        assert!(found.iter().any(|process| process.here && process.program.as_deref().is_some_and(is_cmd)), "{found:?}");
        let own = std::env::current_exe().expect("this test");
        let name = own.file_name().expect("named").to_string_lossy().into_owned();
        // Other tests start this same program, so it is told by its id.
        let others = ids_named(&[&name]).expect("listed");
        assert!(others.iter().all(|(id, _)| *id != std::process::id()), "this process is left out");
    }
}
