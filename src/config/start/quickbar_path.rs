//! The Quickbar's edits, each built from the list `settings.ini` holds now
//! (the default list when it holds none), never from one resolved earlier,
//! so no edit can drop an entry another just added. An app, file or folder
//! put on it is a quick command that opens the path, made behind the scenes,
//! and its entry at the end, in one step. The command opens a path, so it
//! asks before its first run like any other; nothing here touches trust.

// -- Crate Imports --
use super::record_id::{IdDrawer, IdSource};
use crate::config::look::BandEntry;
use crate::config::settings::{Edit, SettingsStore, StoreOperation};

/// One change to the Quickbar: an entry added at the end, or the entry at a
/// place in the list taken off.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum BandChange {
    Add(BandEntry),
    Remove(usize),
}

/// The Quickbar as `store` holds it, or the default list.
pub fn written_band(store: &SettingsStore) -> Vec<BandEntry> {
    store
        .look()
        .start_band
        .clone()
        .unwrap_or_else(BandEntry::default_band)
}

/// The operation making `change` on the Quickbar `store` holds, and the
/// entry it adds or takes off; `None` when it changes nothing.
pub fn band_change(
    store: &SettingsStore,
    change: BandChange,
) -> Option<(StoreOperation, BandEntry)> {
    let mut band = written_band(store);
    let entry = match change {
        BandChange::Add(entry) if !band.contains(&entry) => {
            band.push(entry.clone());
            entry
        }
        BandChange::Remove(place) if place < band.len() => band.remove(place),
        _ => return None,
    };
    Some((Edit::Band(band).operation(), entry))
}

/// The operations that add a command opening `path` and put it at the end
/// of the Quickbar `store` holds, with the command's name. `None` for a
/// blank path.
pub fn add_path_to_quickbar(
    store: &SettingsStore,
    path: &str,
    source: &mut dyn IdSource,
    held_ids: &[String],
) -> Option<(Vec<StoreOperation>, String)> {
    let path = path.trim();
    if path.is_empty() {
        return None;
    }
    let name = path_name(path);
    let id = IdDrawer::new(source, store.start().span_names(), held_ids).draw();
    let section = format!("command.{id}");
    let lines = vec![
        format!("[{section}]"),
        "kind = open".to_owned(),
        format!("name = {name}"),
        format!("target = path:{path}"),
    ];
    let mut entries = written_band(store);
    entries.push(BandEntry::Command(id));
    let operations = vec![
        StoreOperation::InsertRecord {
            section,
            lines,
            after: None,
        },
        Edit::Band(entries).operation(),
    ];
    Some((operations, name))
}

/// What a command opening `path` is called: its last part, a file without
/// its extension, a drive as its letter.
pub fn path_name(path: &str) -> String {
    let trimmed = path.trim_end_matches(['\\', '/']);
    let last = trimmed.rsplit(['\\', '/']).next().unwrap_or(trimmed);
    let stem = match last.rsplit_once('.') {
        Some((stem, extension))
            if !stem.is_empty() && !extension.is_empty() && extension.len() <= 4 =>
        {
            stem
        }
        _ => last,
    };
    if stem.is_empty() {
        trimmed.to_owned()
    } else {
        stem.to_owned()
    }
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::{BandChange, add_path_to_quickbar, band_change, path_name, written_band};
    use crate::config::look::BandEntry;
    use crate::config::start::IdSource;
    use crate::config::{StoreOperation, store_from_text};

    struct Counting(u64);

    impl IdSource for Counting {
        fn next_value(&mut self) -> u64 {
            self.0 += 1;
            self.0
        }
    }

    #[test]
    fn a_path_is_named_by_its_last_part_without_the_extension() {
        assert_eq!(path_name(r"C:\Tools\notepad++.exe"), "notepad++");
        assert_eq!(path_name(r"F:\Dev\hexway\"), "hexway");
        assert_eq!(path_name(r"C:\Users\Lena\Desktop\Code.lnk"), "Code");
        assert_eq!(path_name(r"D:\"), "D:");
        assert_eq!(path_name(r"C:\Data\archive.2024"), "archive");
        assert_eq!(path_name(r"C:\Data\.config"), ".config");
    }

    #[test]
    fn the_command_opens_the_path_and_lands_last_on_the_quickbar() {
        let store = store_from_text(
            "[start]\nband = builtin:lock\n[command.00000001]\nkind = search\nquery = x\n",
        );
        let (operations, name) =
            add_path_to_quickbar(&store, r"F:\Dev\hexway", &mut Counting(0), &[])
                .expect("a command");
        assert_eq!(name, "hexway");
        match &operations[0] {
            StoreOperation::InsertRecord { section, lines, .. } => {
                assert_eq!(section, "command.00000002");
                assert!(lines.contains(&r"target = path:F:\Dev\hexway".to_owned()));
                assert!(lines.contains(&"kind = open".to_owned()));
            }
            other => panic!("{other:?}"),
        }
        match &operations[1] {
            StoreOperation::SetKey { key, value, .. } => {
                assert_eq!(key, "band");
                assert_eq!(value, "builtin:lock, command.00000002");
            }
            other => panic!("{other:?}"),
        }
        let (after, _) = store.with_operations(&operations).expect("it applies");
        let command = &after.start().commands()[1];
        assert_eq!(command.name, "hexway");
    }

    #[test]
    fn a_blank_path_adds_nothing() {
        assert!(add_path_to_quickbar(&store_from_text(""), "  ", &mut Counting(0), &[]).is_none());
    }

    fn after(
        store: &crate::config::SettingsStore,
        change: BandChange,
    ) -> crate::config::SettingsStore {
        let (operation, _) = band_change(store, change).expect("a change");
        store.with_operations(&[operation]).expect("it applies").0
    }

    #[test]
    fn each_change_builds_on_the_one_before_and_never_drops_an_entry() {
        let store = store_from_text("");
        let winver = BandEntry::Builtin("run_dialog".to_owned());
        let calc = BandEntry::Builtin("calculator".to_owned());
        let added = after(&store, BandChange::Add(winver.clone()));
        assert_eq!(written_band(&added).last(), Some(&winver), "the chip shows");
        let twice = after(&added, BandChange::Add(calc.clone()));
        let band = written_band(&twice);
        assert!(band.contains(&winver) && band.contains(&calc), "{band:?}");
        let snip = written_band(&twice)
            .iter()
            .position(|entry| *entry == BandEntry::Builtin("snip".to_owned()))
            .expect("snip");
        let removed = after(&twice, BandChange::Remove(snip));
        let band = written_band(&removed);
        assert!(band.contains(&winver) && band.contains(&calc), "{band:?}");
        assert!(!band.contains(&BandEntry::Builtin("snip".to_owned())));
        assert!(band_change(&removed, BandChange::Add(calc)).is_none());
        assert!(band_change(&removed, BandChange::Remove(99)).is_none());
    }

    #[test]
    fn a_path_added_then_another_chip_removed_leaves_no_command_behind() {
        let store = store_from_text("");
        let (operations, _) =
            add_path_to_quickbar(&store, r"C:\Windows\winver.exe", &mut Counting(0), &[])
                .expect("a command");
        let added = store.with_operations(&operations).expect("it applies").0;
        let removed = after(&added, BandChange::Remove(0));
        let band = written_band(&removed);
        let commands = removed.start().commands();
        assert_eq!(commands.len(), 1);
        assert!(
            band.contains(&BandEntry::Command(commands[0].id.clone())),
            "{band:?}"
        );
        assert_eq!(band.len(), BandEntry::default_band().len());
    }

    #[test]
    fn the_band_start_shows_is_the_band_the_file_holds_after_every_commit_and_walk() {
        use crate::config::{ConfigFile, Step, StepDirection, plan_step, resolve};
        let shown = |store: &crate::config::SettingsStore| {
            resolve(store.look(), &ConfigFile::default(), &[], crate::config::ThemeRules::UNCHECKED)
                .settings
                .start_band
        };
        let store = store_from_text("");
        assert_eq!(shown(&store), written_band(&store));
        let winver = BandEntry::Builtin("run_dialog".to_owned());
        let (operation, _) = band_change(&store, BandChange::Add(winver)).expect("a change");
        let (added, changes) = store.with_operations(&[operation]).expect("it applies");
        assert_eq!(shown(&added), written_band(&added));
        let removed = after(&added, BandChange::Remove(0));
        assert_eq!(shown(&removed), written_band(&removed));
        let step = Step {
            label: String::new(),
            changes,
        };
        let undo = plan_step(&step, &added, StepDirection::Undo);
        let (walked, _) = added.with_operations(&undo.operations).expect("it applies");
        assert_eq!(shown(&walked), written_band(&walked));
        assert_eq!(written_band(&walked), BandEntry::default_band());
    }
}
