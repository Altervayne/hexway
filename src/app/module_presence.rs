//! Which modules are added, read once as the program starts, from the record
//! of the install it sits in and nothing else. A copy that is no install, a
//! debug build or a copied folder, has every module. A record that is there
//! but cannot be read says nothing: a module with a program of its own counts
//! as added when that program stands beside this one, and Hexboard, which has
//! none and records, counts as not added. A record Setup has not finished
//! lists its modules, and says that Setup is not done.

// -- Std Imports --
use std::path::Path;
use std::time::Duration;

// -- Crate Imports --
use super::install_folder::{InstallRead, read_install};
use crate::config::{InstallRecord, MODULE_PROGRAMS, ModuleSet};
use crate::platform::default_install_folder;

/// How long a record that could not be read is left before the second look:
/// Setup may be writing it, or a scanner reading it.
const SECOND_LOOK_AFTER: Duration = Duration::from_millis(100);

/// What the record of the install came to.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RecordHealth {
    /// This copy is no install.
    NoInstall,
    /// The record is there and cannot be read.
    Unreadable,
    /// The record reads, and Setup is at work on the install or stopped before
    /// it was done.
    UnderWay,
    Read,
}

/// The modules added, and how that is known.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct InstalledModules {
    pub set: ModuleSet,
    pub health: RecordHealth,
}

/// The modules of the install this program sits in.
pub fn installed_modules() -> InstalledModules {
    let program = std::env::current_exe().ok();
    let Some(folder) = program.as_deref().and_then(Path::parent) else {
        return InstalledModules { set: ModuleSet::ALL, health: RecordHealth::NoInstall };
    };
    let installed = modules_in(folder, default_install_folder().as_deref(), SECOND_LOOK_AFTER);
    match installed.health {
        RecordHealth::Unreadable => eprintln!(
            "hexway: install.ini cannot be read: a module counts as added when its program is beside Hexway's, and the clipboard is not recorded"
        ),
        RecordHealth::UnderWay => eprintln!("hexway: Setup has not finished here, so the clipboard is not recorded"),
        RecordHealth::NoInstall | RecordHealth::Read => {}
    }
    installed
}

/// The same, read again while Hexway runs, without a word or a wait.
pub(in crate::app) fn installed_modules_again() -> Option<InstalledModules> {
    let program = std::env::current_exe().ok()?;
    Some(modules_in(program.parent()?, default_install_folder().as_deref(), Duration::ZERO))
}

/// The modules of `folder`, the default folder given; a record that cannot be
/// read is read again after `second_look`.
fn modules_in(folder: &Path, default: Option<&Path>, second_look: Duration) -> InstalledModules {
    let mut read = read_install(folder, default);
    if is_unreadable(&read) {
        std::thread::sleep(second_look);
        read = read_install(folder, default);
    }
    match read {
        InstallRead::Trusted(record) if !says_nothing(&record) => {
            let health = if record.interrupted() { RecordHealth::UnderWay } else { RecordHealth::Read };
            InstalledModules { set: ModuleSet::of(&record), health }
        }
        InstallRead::NoInstall => InstalledModules { set: ModuleSet::ALL, health: RecordHealth::NoInstall },
        InstallRead::Trusted(_) | InstallRead::Unreadable => {
            InstalledModules { set: programs_beside(folder), health: RecordHealth::Unreadable }
        }
    }
}

fn is_unreadable(read: &InstallRead) -> bool {
    match read {
        InstallRead::Unreadable => true,
        InstallRead::Trusted(record) => says_nothing(record),
        InstallRead::NoInstall => false,
    }
}

/// Whether `record` lacks what every install writes, Hexway's own section: an
/// emptied, cut short or garbled file, which reads as a record all the same.
fn says_nothing(record: &InstallRecord) -> bool {
    !record.programs.iter().any(|program| program.token == "hexway")
}

/// The modules whose own program stands in `folder`.
fn programs_beside(folder: &Path) -> ModuleSet {
    let there = MODULE_PROGRAMS.iter().filter(|program| program.file.is_some_and(|file| folder.join(file).is_file()));
    there.fold(ModuleSet::NONE, |set, program| set.with(program.module))
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::{InstalledModules, RecordHealth, modules_in};
    use crate::app::install_folder::resolved_folder;
    use crate::app::uninstall::scratch_harness::ScratchFolder;
    use crate::config::{Module, ModuleSet};
    use std::path::Path;
    use std::time::Duration;

    fn read(folder: &Path, default: Option<&Path>) -> InstalledModules {
        modules_in(folder, default, Duration::ZERO)
    }

    /// A record naming `folder` that lists Hexway and `tokens`.
    fn write_record(folder: &Path, named: &Path, tokens: &[&str]) {
        let programs: String = tokens.iter().map(|token| format!("\r\n[program.{token}]\r\nversion = 1.0.0\r\n")).collect();
        let record = format!(
            "[install]\r\nschema = 1\r\nfolder = {}\r\nversion = 1.0.0\r\n\r\n[program.hexway]\r\nfiles = hexway.exe\r\n{programs}",
            named.display()
        );
        std::fs::write(folder.join("install.ini"), record).expect("record written");
    }

    fn place_programs(folder: &Path, files: &[&str]) {
        for file in files {
            std::fs::write(folder.join(file), "a program").expect("written");
        }
    }

    #[test]
    fn a_copy_that_is_no_install_has_every_module() {
        let scratch = ScratchFolder::new("modules-none");
        let every = InstalledModules { set: ModuleSet::ALL, health: RecordHealth::NoInstall };
        assert_eq!(read(&scratch.path, None), every, "no record");
        write_record(&scratch.path, Path::new(r"C:\Elsewhere\Hexway"), &["hexpick"]);
        assert_eq!(read(&scratch.path, None), every, "a copied folder: its record names another");
    }

    #[test]
    fn a_trusted_record_gives_exactly_what_it_lists_whatever_programs_are_there() {
        let scratch = ScratchFolder::new("modules-listed");
        let named = resolved_folder(&scratch.path).expect("resolved");
        place_programs(&scratch.path, &["hexpick.exe", "hexsnap.exe", "hexspan.exe"]);
        for (tokens, set) in [
            (&[][..], ModuleSet::NONE),
            (&["hexsnap"][..], ModuleSet::NONE.with(Module::Hexsnap)),
            (&["hexspan", "hexboard"][..], ModuleSet::NONE.with(Module::Hexspan).with(Module::Hexboard)),
            (&["hexpick", "hexsnap", "hexspan", "hexboard"][..], ModuleSet::ALL),
        ] {
            write_record(&scratch.path, &named, tokens);
            assert_eq!(read(&scratch.path, None), InstalledModules { set, health: RecordHealth::Read }, "{tokens:?}");
        }
    }

    #[test]
    fn with_an_unreadable_record_a_program_beside_counts_and_hexboard_never_does() {
        let scratch = ScratchFolder::new("modules-unreadable");
        // A folder in the record's place cannot be read as a file.
        std::fs::create_dir(scratch.path.join("install.ini")).expect("in its place");
        let unreadable = |set| InstalledModules { set, health: RecordHealth::Unreadable };
        assert_eq!(read(&scratch.path, None), unreadable(ModuleSet::NONE));
        place_programs(&scratch.path, &["hexpick.exe", "hexspan.exe", "hexboard.exe"]);
        assert_eq!(read(&scratch.path, None), unreadable(ModuleSet::NONE.with(Module::Hexpick).with(Module::Hexspan)));
    }

    #[test]
    fn an_emptied_or_garbled_record_in_the_default_folder_is_unreadable_not_an_install_without_modules() {
        let scratch = ScratchFolder::new("modules-garbled");
        place_programs(&scratch.path, &["hexsnap.exe"]);
        for text in ["", "\0\0\0\0", "nothing of an install"] {
            std::fs::write(scratch.path.join("install.ini"), text).expect("written");
            let expected = InstalledModules { set: ModuleSet::NONE.with(Module::Hexsnap), health: RecordHealth::Unreadable };
            assert_eq!(read(&scratch.path, Some(&scratch.path)), expected, "{text:?}");
        }
    }

    #[test]
    fn a_record_cut_short_after_its_folder_is_unreadable_not_an_install_without_modules() {
        let scratch = ScratchFolder::new("modules-cut");
        let named = resolved_folder(&scratch.path).expect("resolved");
        place_programs(&scratch.path, &["hexspan.exe"]);
        let head = format!("[install]\r\nschema = 1\r\nfolder = {}\r\nversion = 1.0.0\r\n", named.display());
        for rest in ["", "\r\n[program.hexboard]\r\nfiles = hexway.exe\r\n"] {
            std::fs::write(scratch.path.join("install.ini"), format!("{head}{rest}")).expect("written");
            let expected = InstalledModules { set: ModuleSet::NONE.with(Module::Hexspan), health: RecordHealth::Unreadable };
            assert_eq!(read(&scratch.path, None), expected, "{rest:?}");
        }
    }

    #[test]
    fn a_record_setup_has_not_finished_gives_its_modules_and_says_so() {
        let scratch = ScratchFolder::new("modules-under-way");
        let named = resolved_folder(&scratch.path).expect("resolved");
        write_record(&scratch.path, &named, &["hexsnap", "hexboard"]);
        let path = scratch.path.join("install.ini");
        let done = std::fs::read_to_string(&path).expect("read");
        std::fs::write(&path, done.replacen("version = 1.0.0", "version = 1.0.0\r\ninstalling = 1.4.0", 1)).expect("written");
        let set = ModuleSet::NONE.with(Module::Hexsnap).with(Module::Hexboard);
        assert_eq!(read(&scratch.path, None), InstalledModules { set, health: RecordHealth::UnderWay });
        std::fs::write(&path, done).expect("written");
        assert_eq!(read(&scratch.path, None), InstalledModules { set, health: RecordHealth::Read });
    }
}
