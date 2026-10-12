//! The calendar file slots as the reader takes them: each path with its
//! `%VAR%` references expanded, refused when what it expands to is not a
//! full path on this PC, then refused when it names the same file as an
//! earlier slot or a file in Hexway's own folders, which hold Hexway's files
//! and never a calendar. Paths are compared as written, normalized without
//! touching the disk: case, separators, `.` and `..` steps, the `\\?\` and
//! `\\localhost\c$` spellings. The worker compares the files themselves too,
//! for the names only the disk knows. A refused slot is read as if empty.

// -- Std Imports --
use std::path::{Path, PathBuf};

// -- Crate Imports --
use super::calendar_keys::{CALENDAR_FILE_SLOTS, is_full_path};
use crate::config::environment::expand_environment_variables;
use crate::config::paths::hexway_folder;

/// What one slot gives the reader.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum CalendarPath {
    Unset,
    /// The path to read, expanded.
    Read(PathBuf),
    /// The same file as the slot at this place.
    SameAs(usize),
    /// A file in Hexway's own folders.
    HexwayFolder,
    /// Expanded, it is not a full path on this PC.
    NotLocal,
}

/// Hexway's own folders, where no calendar is read.
pub fn hexway_folders() -> Vec<PathBuf> {
    ["APPDATA", "LOCALAPPDATA"]
        .into_iter()
        .filter_map(hexway_folder)
        .collect()
}

/// The slots of `files` as the reader takes them, expanded now.
pub fn calendar_paths(files: &[Option<String>; CALENDAR_FILE_SLOTS]) -> [CalendarPath; CALENDAR_FILE_SLOTS] {
    calendar_paths_with(files, expand_environment_variables, &hexway_folders())
}

/// `path` as compared: lower case, separators as backslashes, a long or a
/// loopback share's spelling as the plain one, `.` and `..` steps taken, no
/// trailing separator.
fn compared(path: &str) -> String {
    let mut path = path.replace('/', "\\").to_lowercase();
    for (long, plain) in [(r"\\?\unc\", r"\\"), (r"\\?\", ""), (r"\\.\", "")] {
        if let Some(rest) = path.strip_prefix(long) {
            path = format!("{plain}{rest}");
            break;
        }
    }
    for host in [r"\\localhost\", r"\\127.0.0.1\"] {
        let drive = path.strip_prefix(host).and_then(|rest| {
            let mut letters = rest.chars();
            match (letters.next(), letters.next()) {
                (Some(letter), Some('$')) if letter.is_ascii_alphabetic() => Some(format!("{letter}:{}", &rest[2..])),
                _ => None,
            }
        });
        if let Some(drive) = drive {
            path = drive;
        }
    }
    let share = path.starts_with(r"\\");
    let mut steps: Vec<&str> = Vec::new();
    for step in path.split('\\').filter(|step| !step.is_empty()) {
        match step {
            "." => {}
            // The root (a drive, or a share's server and name) stays.
            ".." if steps.len() > if share { 2 } else { 1 } => {
                steps.pop();
            }
            ".." => {}
            step => steps.push(step),
        }
    }
    let joined = steps.join("\\");
    if share { format!(r"\\{joined}") } else { joined }
}

/// The paths with an injected expansion and Hexway's own folders.
fn calendar_paths_with(
    files: &[Option<String>; CALENDAR_FILE_SLOTS],
    expand: impl Fn(&str) -> String,
    own: &[PathBuf],
) -> [CalendarPath; CALENDAR_FILE_SLOTS] {
    let expanded: Vec<Option<String>> = files
        .iter()
        .map(|file| file.as_deref().map(|path| expand(path.trim())))
        .collect();
    let own: Vec<String> = own
        .iter()
        .map(|folder| compared(&folder.to_string_lossy()) + "\\")
        .collect();
    let readable = |slot: usize| expanded[slot].as_deref().filter(|path| is_full_path(path));
    std::array::from_fn(|slot| {
        let Some(path) = &expanded[slot] else {
            return CalendarPath::Unset;
        };
        if !is_full_path(path) {
            return CalendarPath::NotLocal;
        }
        let this = compared(path);
        if let Some(earlier) = (0..slot).find(|earlier| readable(*earlier).is_some_and(|other| compared(other) == this)) {
            return CalendarPath::SameAs(earlier);
        }
        if own.iter().any(|folder| this.starts_with(folder.as_str())) {
            return CalendarPath::HexwayFolder;
        }
        CalendarPath::Read(PathBuf::from(path))
    })
}

/// The name a calendar file is shown by: its file name alone, never the
/// folders above it.
pub fn calendar_file_name(path: &str) -> String {
    let path = path.trim().replace('/', "\\");
    Path::new(&path)
        .file_name()
        .map_or_else(|| path.clone(), |name| name.to_string_lossy().into_owned())
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::{CalendarPath, calendar_file_name, calendar_paths_with, compared};
    use std::path::PathBuf;

    fn expand(path: &str) -> String {
        path.replace("%USERPROFILE%", r"C:\Users\me").replace("%WEB%", "https://example.test")
    }

    #[test]
    fn a_slot_naming_a_file_already_read_or_hexways_folder_is_refused() {
        let files = [
            Some(r"%USERPROFILE%\Cal\work.ics".to_owned()),
            Some("c:/users/ME/cal/WORK.ics".to_owned()),
            Some(r"C:\Users\me\AppData\Roaming\Hexway\settings.ini".to_owned()),
            None,
        ];
        let own = [PathBuf::from(r"C:\Users\me\AppData\Roaming\Hexway")];
        let paths = calendar_paths_with(&files, expand, &own);
        assert_eq!(paths[0], CalendarPath::Read(PathBuf::from(r"C:\Users\me\Cal\work.ics")));
        assert_eq!(paths[1], CalendarPath::SameAs(0));
        assert_eq!(paths[2], CalendarPath::HexwayFolder);
        assert_eq!(paths[3], CalendarPath::Unset);
        let beside = [Some(r"C:\Users\me\AppData\Roaming\Hexway2\cal.ics".to_owned()), None, None, None];
        assert!(matches!(calendar_paths_with(&beside, expand, &own)[0], CalendarPath::Read(_)));
        let trailing = [Some(r"C:\Cal\work.ics".to_owned()), Some(r"C:\Cal\work.ics\".to_owned()), None, None];
        assert_eq!(calendar_paths_with(&trailing, expand, &own)[1], CalendarPath::SameAs(0));
    }

    #[test]
    fn every_spelling_of_one_file_compares_the_same() {
        let plain = compared(r"C:\Cal\work.ics");
        for spelling in [
            r"c:\cal\.\work.ics",
            r"C:\Cal\Old\..\work.ics",
            r"\\?\C:\Cal\work.ics",
            r"\\localhost\c$\Cal\work.ics",
            r"\\127.0.0.1\C$\cal\work.ics",
            "C:/Cal//work.ics/",
        ] {
            assert_eq!(compared(spelling), plain, "{spelling}");
        }
        assert_eq!(compared(r"\\?\UNC\server\share\cal.ics"), compared(r"\\SERVER\share\x\..\cal.ics"));
        assert_eq!(compared(r"C:\..\..\Cal\work.ics"), plain, "the drive stays");
        assert_ne!(compared(r"\\server\share\..\other\cal.ics"), compared(r"\\server\other\cal.ics"));
    }

    #[test]
    fn a_path_that_expands_to_no_full_path_is_refused() {
        let files = [
            Some(r"%UNSET%\work.ics".to_owned()),
            Some(r"%WEB%/cal.ics".to_owned()),
            Some(r"%USERPROFILE%\cal.ics".to_owned()),
            None,
        ];
        let paths = calendar_paths_with(&files, expand, &[]);
        assert_eq!(paths[0], CalendarPath::NotLocal);
        assert_eq!(paths[1], CalendarPath::NotLocal);
        assert_eq!(paths[2], CalendarPath::Read(PathBuf::from(r"C:\Users\me\cal.ics")));
    }

    #[test]
    fn a_file_shows_by_its_name_alone() {
        assert_eq!(calendar_file_name(r"C:\Users\me\Cal\work.ics"), "work.ics");
        assert_eq!(calendar_file_name("d:/team, project.ics"), "team, project.ics");
        assert_eq!(calendar_file_name(r"\\server\share\cal.ics"), "cal.ics");
    }
}
