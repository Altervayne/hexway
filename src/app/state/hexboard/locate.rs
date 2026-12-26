//! What an item opens: the link a text is, or the one file it holds when that
//! runs nothing. A file that may run something is only ever shown in its
//! folder. The shelf's list of endings says which do, and Windows' own, which
//! is asked here since it reads the registry.

// -- Std Imports --
use std::path::Path;
use std::time::Duration;

// -- Crate Imports --
use super::history_keeper::HistoryKeeper;
use super::person_acts::ActOutcome;
use crate::config::{StoredFile, StoredFormat, name_ending, runs_something};
use crate::hexboard::is_link;
use crate::platform::{drop_missing_paths, is_dangerous_ending};

/// How long an item's files are looked for.
const FILES_LIMIT: Duration = Duration::from_millis(200);

impl HistoryKeeper {
    /// Find what the item `id` opens, or with `folder` the first of its files
    /// that is there.
    pub(super) fn locate(&mut self, id: u64, folder: bool) -> ActOutcome {
        let formats = if self.is_listed(id) { self.store.read_body(id).unwrap_or_default() } else { Vec::new() };
        let found = formats.into_iter().find_map(|format| match format {
            StoredFormat::Text(text) if !folder && is_link(text.trim()) => {
                Some(ActOutcome::Located { target: text.trim().to_owned(), folder })
            }
            StoredFormat::Files(files) if folder => first_there(files).map(|target| ActOutcome::Located { target, folder }),
            StoredFormat::Files(files) if files.len() == 1 => first_there(files).map(|target| {
                if may_run(Path::new(&target), is_dangerous_ending) { ActOutcome::Runs } else { ActOutcome::Located { target, folder } }
            }),
            _ => None,
        });
        found.unwrap_or(ActOutcome::NotLocated)
    }
}

fn first_there(files: Vec<StoredFile>) -> Option<String> {
    let paths = files.into_iter().map(|file| file.path).collect();
    drop_missing_paths(paths, FILES_LIMIT).into_iter().find_map(|path| String::from_utf16(&path).ok())
}

/// Whether opening `path` may run something: a program by its ending, one of
/// the shell's own places, a stream inside a file, or a path that is not whole.
fn may_run(path: &Path, is_dangerous: impl Fn(&str) -> bool) -> bool {
    let is_stream = path.file_name().is_some_and(|name| name.to_string_lossy().contains(':'));
    let ending = name_ending(path);
    is_stream || !path.is_absolute() || runs_something(path) || ending.is_some_and(|ending| ending.starts_with('{') || is_dangerous(&ending))
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::may_run;
    use crate::app::state::hexboard::person_acts::{ActOutcome, PersonAct};
    use crate::app::state::hexboard::test_captures::{NOW, files, folder, items, recording, take, text};
    use crate::app::state::hexboard::history_keeper::HistoryKeeper;
    use crate::config::scratch::ScratchDirectory;
    use std::path::Path;

    fn located(keeper: &mut HistoryKeeper, folder: bool) -> Option<ActOutcome> {
        let id = items(keeper)[0].id;
        keeper.act(PersonAct::Locate { id, folder }, NOW)
    }

    #[test]
    fn a_link_opens_as_it_was_copied_and_any_other_address_does_not() {
        let scratch = ScratchDirectory::new("locate_link");
        let mut keeper = recording(&folder(&scratch));
        for address in ["https://a.example/%TOKEN%", "http://a.example", "mailto:a@b.example"] {
            take(&mut keeper, text(&format!(" {address} ")), NOW);
            let target = address.to_owned();
            assert!(located(&mut keeper, false) == Some(ActOutcome::Located { target, folder: false }), "{address}");
        }
        for text_only in ["file:///C:/Windows/notepad.exe", "ms-settings:about", "C:\\Windows\\notepad.exe", "calc.exe"] {
            take(&mut keeper, text(text_only), NOW);
            assert!(located(&mut keeper, false) == Some(ActOutcome::NotLocated), "{text_only}");
        }
        assert!(keeper.act(PersonAct::Locate { id: 9, folder: false }, NOW) == Some(ActOutcome::NotLocated));
    }

    #[test]
    fn one_file_that_runs_nothing_opens_and_every_other_is_only_shown() {
        let scratch = ScratchDirectory::new("locate_files");
        let mut keeper = recording(&folder(&scratch));
        let made = |name: &str| {
            let path = scratch.path.join(name);
            std::fs::write(&path, "").expect("written");
            path.to_string_lossy().into_owned()
        };
        let (notes, tool, gone) = (made("%TEMP% notes.txt"), made("tool.BAT"), scratch.path.join("gone.txt").to_string_lossy().into_owned());
        let shown = |target: &str| Some(ActOutcome::Located { target: target.to_owned(), folder: true });
        take(&mut keeper, files(&[&notes]), NOW);
        assert!(located(&mut keeper, false) == Some(ActOutcome::Located { target: notes.clone(), folder: false }));
        take(&mut keeper, files(&[&tool]), NOW);
        assert!(located(&mut keeper, false) == Some(ActOutcome::Runs) && located(&mut keeper, true) == shown(&tool));
        take(&mut keeper, files(&[&gone, &notes]), NOW);
        assert!(located(&mut keeper, false) == Some(ActOutcome::NotLocated) && located(&mut keeper, true) == shown(&notes));
        take(&mut keeper, files(&[&gone]), NOW);
        assert!(located(&mut keeper, false) == Some(ActOutcome::NotLocated) && located(&mut keeper, true) == Some(ActOutcome::NotLocated));
    }

    #[test]
    fn what_may_run_is_told_by_the_shelf_s_list_windows_and_the_shape_of_the_path() {
        let runs = |path: &str| may_run(Path::new(path), |ending| ending == "odd");
        for path in [
            r"C:\a\b.exe", r"C:\a\b.lnk", r"C:\a\b.url", r"C:\a\b.msi", r"C:\a\b.ps1. ", r"C:\a\b.odd", r"C:\a\b.txt:c.txt",
            r"C:\a\b.{20D04FE0-3AEA-1069-A2D8-08002B30309D}", r"b.txt", r"..\b.txt",
        ] {
            assert!(runs(path), "{path}");
        }
        for path in [r"C:\a\b.txt", r"C:\a\b", r"\\server\share\b.pdf", r"C:\a.exe\b.png"] {
            assert!(!runs(path), "{path}");
        }
    }
}
