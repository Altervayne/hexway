//! The variables a launched program inherits, brought up to date before each
//! launch the way Explorer does it: Hexway's own are the ones Windows held at
//! sign-in, and `ShellExecuteExW` takes no others, so what changed since is
//! applied to this process. The first look corrects `Path` and adds
//! what this process lacks, so a variable given to it on purpose survives;
//! later looks apply what changed since the one before. The variables Hexway finds its own folders
//! by are never touched. Reads the registry, so never on the UI thread.

// -- Std Imports --
use std::collections::BTreeMap;
use std::ffi::{OsStr, OsString, c_void};
use std::os::windows::ffi::{OsStrExt, OsStringExt};
use std::sync::{Mutex, PoisonError};

// -- Windows Imports --
use windows::Win32::Foundation::{CloseHandle, HANDLE};
use windows::Win32::Security::{TOKEN_DUPLICATE, TOKEN_QUERY};
use windows::Win32::System::Environment::{CreateEnvironmentBlock, DestroyEnvironmentBlock, SetEnvironmentVariableW};
use windows::Win32::System::Threading::{GetCurrentProcess, OpenProcessToken};
use windows::core::PCWSTR;

/// `Path`, in lower case.
const PATH_KEY: &str = "path";
/// Hexway's settings, state, scratch files and Windows' own programs are
/// found by these, in lower case.
const PROTECTED: [&str; 6] = ["appdata", "localappdata", "userprofile", "temp", "tmp", "systemroot"];
/// Hexway's own switches, in lower case.
const PROTECTED_PREFIX: &str = "hexway_";
const EQUALS: u16 = b'=' as u16;

/// Each variable's name as written and its value, by its name in lower case:
/// Windows ignores the case of a name.
type Variables = BTreeMap<String, (OsString, OsString)>;

/// What the last look read; `None` before the first.
static LAST_LOOK: Mutex<Option<Variables>> = Mutex::new(None);

/// What to do to this process's variables.
#[derive(Debug, Default, PartialEq, Eq)]
struct Changes {
    set: Vec<(OsString, OsString)>,
    remove: Vec<OsString>,
}

/// Bring this process's variables up to date with the ones Windows holds for
/// the person now. A failed read changes nothing. Unit tests share one
/// process, so there it does nothing.
pub(super) fn refresh_launch_environment() {
    if cfg!(test) {
        return;
    }
    // Held to the end, so two launches never apply their looks interleaved.
    let mut last_look = LAST_LOOK.lock().unwrap_or_else(PoisonError::into_inner);
    let Some(fresh) = read_fresh_variables() else {
        eprintln!("hexway: the current environment variables could not be read; launching with the ones already held");
        return;
    };
    let changes = changes_between(last_look.as_ref(), &fresh, &held_variables());
    for (name, value) in &changes.set {
        write_variable(name, Some(value));
    }
    for name in &changes.remove {
        write_variable(name, None);
    }
    *last_look = Some(fresh);
}

// ############
// # Decision #
// ############

/// What `fresh` changes: against `previous` when there is one, else a
/// new `Path` and the variables missing from the `inherited` ones.
fn changes_between(previous: Option<&Variables>, fresh: &Variables, inherited: &Variables) -> Changes {
    let Some(previous) = previous else {
        let is_wanted = |key: &str, value: &OsString| match inherited.get(key) {
            Some((_, held)) => key == PATH_KEY && held != value,
            None => !is_protected(key),
        };
        return Changes {
            set: fresh.iter().filter(|(key, (_, value))| is_wanted(key, value)).map(|(_, variable)| variable.clone()).collect(),
            remove: Vec::new(),
        };
    };
    let value_in = |variables: &Variables, key: &str| variables.get(key).map(|(_, value)| value.clone());
    Changes {
        set: fresh
            .iter()
            .filter(|(key, (_, value))| !is_protected(key) && value_in(previous, key).as_ref() != Some(value))
            .map(|(_, variable)| variable.clone())
            .collect(),
        remove: previous
            .iter()
            .filter(|(key, _)| !is_protected(key) && !fresh.contains_key(*key))
            .map(|(_, (name, _))| name.clone())
            .collect(),
    }
}

fn is_protected(key: &str) -> bool {
    PROTECTED.contains(&key) || key.starts_with(PROTECTED_PREFIX)
}

/// The variables this process holds.
fn held_variables() -> Variables {
    std::env::vars_os().map(|(name, value)| (folded(&name), (name, value))).collect()
}

fn folded(name: &OsStr) -> String {
    name.to_string_lossy().to_lowercase()
}

/// The variables of an environment block: `NAME=value` entries, each ended by
/// a NUL. An entry with no name, such as a drive's folder (`=C:=C:\...`), or
/// with no `=` is skipped.
fn parse_block(block: &[u16]) -> Variables {
    block
        .split(|unit| *unit == 0)
        .filter_map(|entry| {
            let equals = entry.iter().position(|unit| *unit == EQUALS).filter(|at| *at > 0)?;
            let name = OsString::from_wide(&entry[..equals]);
            Some((folded(&name), (name, OsString::from_wide(&entry[equals + 1..]))))
        })
        .collect()
}

// ###########
// # Windows #
// ###########

/// The variables Windows would give a program the person started now, or
/// `None` when they cannot be read or come without a `Path`.
fn read_fresh_variables() -> Option<Variables> {
    let mut token = HANDLE::default();
    // SAFETY: the current process's pseudo handle; the token handle is closed
    // below.
    unsafe { OpenProcessToken(GetCurrentProcess(), TOKEN_QUERY | TOKEN_DUPLICATE, &mut token) }.ok()?;
    let mut block: *mut c_void = std::ptr::null_mut();
    // SAFETY: the token is open with the access the call asks for, and `block`
    // receives a block destroyed below.
    let created = unsafe { CreateEnvironmentBlock(&mut block, Some(token), false) };
    // SAFETY: the token opened above, closed once.
    let _ = unsafe { CloseHandle(token) };
    created.ok()?;
    if block.is_null() {
        return None;
    }
    // SAFETY: the call succeeded, so `block` holds NUL-terminated UTF-16
    // entries ended by an empty one; it is destroyed once, after the copy
    // `parse_block` makes.
    let variables = unsafe {
        let variables = parse_block(std::slice::from_raw_parts(block.cast::<u16>(), block_length(block.cast())));
        let _ = DestroyEnvironmentBlock(block);
        variables
    };
    variables.contains_key(PATH_KEY).then_some(variables)
}

/// The length of a block in UTF-16 units, without its closing NUL.
///
/// # Safety
///
/// `block` points to NUL-terminated entries ended by an empty one.
unsafe fn block_length(block: *const u16) -> usize {
    let mut length = 0;
    // SAFETY: every unit up to the empty entry's NUL is readable, and the walk
    // stops there.
    unsafe {
        while *block.add(length) != 0 {
            while *block.add(length) != 0 {
                length += 1;
            }
            length += 1;
        }
    }
    length
}

/// Set a variable of this process, or remove it. The call
/// `std::env::set_var` makes, without its panic when Windows refuses a value;
/// a refused one stays as it was.
fn write_variable(name: &OsStr, value: Option<&OsString>) {
    let name = wide(name);
    let value = value.map(|value| wide(value));
    let value = value.as_ref().map_or(PCWSTR::null(), |value| PCWSTR(value.as_ptr()));
    // SAFETY: both strings are NUL-terminated and outlive the call; a null
    // value removes the variable. Windows guards a process's variables with
    // its own lock, so this is safe while other threads read or write them, as
    // `std::env::set_var` documents for Windows.
    let _ = unsafe { SetEnvironmentVariableW(PCWSTR(name.as_ptr()), value) };
}

/// NUL-terminated UTF-16.
fn wide(text: &OsStr) -> Vec<u16> {
    text.encode_wide().chain(std::iter::once(0)).collect()
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::{Changes, Variables, block_length, changes_between, parse_block, read_fresh_variables};
    use std::ffi::OsString;

    fn block(entries: &[&str]) -> Vec<u16> {
        let mut units: Vec<u16> = entries.iter().flat_map(|entry| entry.encode_utf16().chain([0])).collect();
        units.push(0);
        units
    }

    fn variables(entries: &[&str]) -> Variables {
        parse_block(&block(entries))
    }

    fn changes(set: &[(&str, &str)], remove: &[&str]) -> Changes {
        Changes {
            set: set.iter().map(|(name, value)| (OsString::from(name), OsString::from(value))).collect(),
            remove: remove.iter().map(OsString::from).collect(),
        }
    }

    #[test]
    fn the_first_look_updates_path_and_adds_what_is_missing() {
        let fresh = variables(&["JAVA_HOME=C:\\java", "NEW=1", "Path=C:\\old;C:\\new", "TEMP=D:\\temp"]);
        let held = variables(&["Java_Home=C:\\mine", "OWN=1", "PATH=C:\\old"]);
        let updated = changes(&[("NEW", "1"), ("Path", "C:\\old;C:\\new")], &[]);
        assert_eq!(changes_between(None, &fresh, &held), updated, "a held value stays, TEMP is protected");
        assert_eq!(changes_between(None, &fresh, &fresh.clone()), Changes::default());
        let without_path = variables(&["JAVA_HOME=C:\\java", "NEW=1"]);
        assert_eq!(changes_between(None, &fresh, &without_path), changes(&[("Path", "C:\\old;C:\\new")], &[]));
    }

    #[test]
    fn a_later_look_applies_what_changed_appeared_or_disappeared() {
        let previous = variables(&["Gone=1", "Kept=1", "Path=C:\\old"]);
        let fresh = variables(&["Added=", "Kept=1", "Path=C:\\new"]);
        // The inherited Path no longer counts.
        let found = changes_between(Some(&previous), &fresh, &variables(&["Path=C:\\new"]));
        assert_eq!(found, changes(&[("Added", ""), ("Path", "C:\\new")], &["Gone"]));
    }

    #[test]
    fn a_later_look_with_no_change_does_nothing() {
        let previous = variables(&["Kept=1", "Path=C:\\old"]);
        let inherited = variables(&["Path=C:\\given;C:\\old"]);
        assert_eq!(changes_between(Some(&previous), &previous.clone(), &inherited), Changes::default());
    }

    #[test]
    fn a_name_in_another_case_is_the_same_variable() {
        let previous = variables(&["Java_Home=C:\\java", "Path=C:\\old"]);
        let same = variables(&["JAVA_HOME=C:\\java", "PATH=C:\\old"]);
        assert_eq!(changes_between(Some(&previous), &same, &Variables::new()), Changes::default());
        let moved = variables(&["JAVA_HOME=C:\\JAVA", "PATH=C:\\old"]);
        assert_eq!(
            changes_between(Some(&previous), &moved, &Variables::new()),
            changes(&[("JAVA_HOME", "C:\\JAVA")], &[]),
            "the case of a value counts"
        );
    }

    #[test]
    fn the_variables_hexway_finds_its_folders_by_are_never_touched() {
        let names = ["APPDATA", "LocalAppData", "USERPROFILE", "TEMP", "Tmp", "SystemRoot", "HEXWAY_TRACE", "hexway_other"];
        let all = |value: &str| {
            let entries: Vec<String> = names.iter().map(|name| format!("{name}={value}")).collect();
            variables(&entries.iter().map(String::as_str).collect::<Vec<_>>())
        };
        let none = Variables::new();
        assert_eq!(all("1").len(), names.len());
        assert_eq!(changes_between(Some(&all("1")), &all("2"), &Variables::new()), Changes::default(), "changed");
        assert_eq!(changes_between(Some(&none), &all("2"), &Variables::new()), Changes::default(), "appeared");
        assert_eq!(changes_between(Some(&all("1")), &none, &Variables::new()), Changes::default(), "disappeared");
        let near = variables(&["HEXWAY=1", "TEMPLATE=1"]);
        assert_eq!(changes_between(Some(&none), &near, &Variables::new()).set.len(), 2, "whole names only");
    }

    #[test]
    fn a_block_gives_its_variables_and_skips_odd_entries() {
        assert!(parse_block(&[]).is_empty());
        assert!(parse_block(&[0, 0]).is_empty());
        let read = variables(&["=C:=C:\\Dev", "=", "no equals", "OPTIONS=a=b=c", "EMPTY="]);
        let expected: Variables = [("options", "OPTIONS", "a=b=c"), ("empty", "EMPTY", "")]
            .into_iter()
            .map(|(key, name, value)| (key.to_owned(), (name.into(), value.into())))
            .collect();
        assert_eq!(read, expected);
        let unended: Vec<u16> = "A=1".encode_utf16().collect();
        assert_eq!(parse_block(&unended).len(), 1);
    }

    #[test]
    fn a_block_ends_at_its_empty_entry() {
        let mut units = block(&["A=1", "BC=2"]);
        units.extend("D=3".encode_utf16().chain([0, 0]));
        // SAFETY: both blocks hold NUL-terminated entries ended by an empty
        // one.
        unsafe {
            assert_eq!(block_length(units.as_ptr()), "A=1".len() + 1 + "BC=2".len() + 1);
            assert_eq!(block_length([0u16, 0].as_ptr()), 0);
        }
    }

    #[test]
    fn windows_gives_the_current_variables_with_a_path() {
        let read = read_fresh_variables().expect("the environment block is read");
        assert!(!read["path"].1.is_empty());
        assert!(read.contains_key("systemroot"));
    }
}
