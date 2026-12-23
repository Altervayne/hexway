//! The restore record on disk: a hold is written and read back whole, a
//! release takes out what was put back and keeps how it ended, a write over
//! another writer's change is refused, a damaged or foreign record is set
//! aside under a new name and never deleted, and keys this version does not
//! know survive every write.

// -- Crate Imports --
use super::{Hold, LastEnd, RecordRead, RecordWriteError, RestoreFile, SetAside};
use crate::config::scratch::ScratchDirectory;

const HERE: &str = "5d1f0c8a93b7e214";

fn hold() -> Hold {
    Hold { owner_id: 14212, owner_started: 134_045_964_123_456_789, before: 2, applied: 3, taken_at: 1_791_801_667 }
}

#[test]
fn a_hold_is_written_and_read_back_whole() {
    let folder = ScratchDirectory::new("restore_hold");
    let mut file = RestoreFile::new(folder.path.join("shell-restore.ini"));
    assert_eq!(file.read(HERE), RecordRead::Absent);
    file.write_hold(HERE, &hold()).expect("written");
    let RecordRead::Here(record) = RestoreFile::new(file.path().to_path_buf()).read(HERE) else {
        panic!("a hold of this installation");
    };
    assert_eq!(record.hold, Some(hold()));
    assert_eq!(record.last_end, Some(LastEnd::Clean));
    let text = std::fs::read_to_string(file.path()).expect("read");
    assert!(text.starts_with("; Hexway puts Windows' taskbar back"), "{text}");
    assert!(text.contains("taken_at = 2026-10-12T10:41:07Z"), "{text}");
}

#[test]
fn a_release_takes_out_what_was_put_back_and_keeps_the_unclean_ends() {
    let folder = ScratchDirectory::new("restore_release");
    let path = folder.path.join("shell-restore.ini");
    let mut file = RestoreFile::new(path.clone());
    file.write_hold(HERE, &hold()).expect("written");
    file.write_release(HERE, LastEnd::Crash, 1_791_899_900).expect("released");
    file.read(HERE);
    file.write_hold(HERE, &hold()).expect("written");
    file.write_release(HERE, LastEnd::Crash, 1_791_900_000).expect("released again");
    let RecordRead::Here(record) = RestoreFile::new(path.clone()).read(HERE) else { panic!("released") };
    assert_eq!(record.hold, None);
    assert_eq!(record.last_end, Some(LastEnd::Crash));
    assert_eq!((record.unclean_at, record.previous_unclean_at), (Some(1_791_900_000), Some(1_791_899_900)));
    let text = std::fs::read_to_string(&path).expect("read");
    for gone in ["owner_pid", "owner_started", "taskbar_state_before", "taskbar_state_applied", "taken_at"] {
        assert!(!text.contains(gone), "{gone} stays after a release: {text}");
    }
    // A clean end later keeps when the unclean ones were found.
    file.write_hold(HERE, &hold()).expect("written");
    file.write_release(HERE, LastEnd::Clean, 1_791_999_999).expect("released");
    let RecordRead::Here(clean) = RestoreFile::new(path).read(HERE) else { panic!("released") };
    assert_eq!(clean.last_end, Some(LastEnd::Clean));
    assert_eq!(clean.unclean_at, Some(1_791_900_000));
}

#[test]
fn a_hold_whose_give_back_is_not_checked_keeps_how_it_ended_until_it_is_released() {
    let folder = ScratchDirectory::new("restore_intended");
    let path = folder.path.join("shell-restore.ini");
    let mut file = RestoreFile::new(path.clone());
    file.write_intended_end(HERE, LastEnd::Clean).expect("no record, nothing written");
    assert!(!path.exists());
    file.write_hold(HERE, &hold()).expect("written");
    let before = std::fs::read_to_string(&path).expect("read");
    // The restore guard's file was never read when it notes the end.
    RestoreFile::new(path.clone()).write_intended_end(HERE, LastEnd::Clean).expect("noted");
    let text = std::fs::read_to_string(&path).expect("read");
    let kept: String = text.lines().filter(|line| !line.starts_with("intended_end")).map(|line| format!("{line}\r\n")).collect();
    let before: String = before.lines().map(|line| format!("{line}\r\n")).collect();
    assert_eq!(kept, before, "nothing else a version without the key reads has changed");
    let RecordRead::Here(record) = file.read(HERE) else { panic!("held") };
    assert_eq!((record.hold, record.intended_end), (Some(hold()), Some(LastEnd::Clean)));
    file.write_release(HERE, LastEnd::Clean, 0).expect("released");
    file.write_intended_end(HERE, LastEnd::Crash).expect("no hold, nothing written");
    assert!(!std::fs::read_to_string(&path).expect("read").contains("intended_end"));
    file.write_hold(HERE, &hold()).expect("written");
    file.write_intended_end(HERE, LastEnd::Crash).expect("noted");
    file.write_hold(HERE, &hold()).expect("held again");
    assert!(!std::fs::read_to_string(&path).expect("read").contains("intended_end"), "a new hold has not ended");
}

#[test]
fn an_end_a_version_without_the_key_left_behind_is_not_the_next_hold_s() {
    let folder = ScratchDirectory::new("restore_stale_end");
    let held = |started: u64, end: &str| {
        format!(
            "[restore]\nschema = 1\ninstallation = {HERE}\nheld = yes\nowner_pid = 7\nowner_started = {started}\n\
             taskbar_state_before = 2\ntaskbar_state_applied = 3\nlast_end = clean\nintended_end = {end}\n"
        )
    };
    let read = |text: String| {
        let path = folder.write("shell-restore.ini", text.as_bytes());
        match RestoreFile::new(path).read(HERE) {
            RecordRead::Here(record) => (record.hold.map(|hold| hold.owner_started), record.intended_end),
            other => panic!("the hold still reads: {other:?}"),
        }
    };
    assert_eq!(read(held(70, "clean 70")), (Some(70), Some(LastEnd::Clean)));
    assert_eq!(read(held(90, "clean 70")), (Some(90), None), "of an earlier hold");
    for damaged in ["clean", "", "soon 70", "clean 70 1"] {
        assert_eq!(read(held(70, damaged)), (Some(70), None), "{damaged:?}");
    }
}

#[test]
fn a_write_over_another_writer_s_change_is_refused() {
    let folder = ScratchDirectory::new("restore_changed");
    let path = folder.path.join("shell-restore.ini");
    let mut owner = RestoreFile::new(path.clone());
    owner.write_hold(HERE, &hold()).expect("written");
    let mut restore = RestoreFile::new(path.clone());
    assert!(matches!(restore.read(HERE), RecordRead::Here(_)));
    restore.write_release(HERE, LastEnd::Crash, 1_791_900_000).expect("the restore command releases");
    assert_eq!(owner.write_release(HERE, LastEnd::Clean, 0), Err(RecordWriteError::ChangedOnDisk));
    let RecordRead::Here(record) = owner.read(HERE) else { panic!("released") };
    assert_eq!(record.last_end, Some(LastEnd::Crash), "the other writer's word stands");
}

#[test]
fn damaged_and_foreign_records_are_set_aside_never_deleted() {
    let folder = ScratchDirectory::new("restore_aside");
    let path = folder.write("shell-restore.ini", b"[restore]\nheld = yes\n");
    let mut file = RestoreFile::new(path.clone());
    assert_eq!(file.read(HERE), RecordRead::Damaged);
    let aside = file.set_aside(SetAside::Damaged, 1_791_801_667).expect("set aside");
    assert!(aside.ends_with("shell-restore.damaged-20261012T104107Z.ini"), "{}", aside.display());
    assert_eq!(std::fs::read(&aside).expect("kept"), b"[restore]\nheld = yes\n");
    assert!(!path.exists());
    file.write_release(HERE, LastEnd::Unknown, 1_791_801_667).expect("a fresh record");
    assert!(matches!(RestoreFile::new(path.clone()).read(HERE), RecordRead::Here(record) if record.last_end == Some(LastEnd::Unknown)));
    std::fs::write(&path, b"[restore]\nheld = yes\n").expect("damaged again");
    let mut again = RestoreFile::new(path);
    again.read(HERE);
    let second = again.set_aside(SetAside::Foreign, 1_791_801_667).expect("set aside");
    assert!(second.to_string_lossy().contains("foreign-20261012T104107Z"), "{}", second.display());
}

#[test]
fn keys_this_version_does_not_know_survive_a_release() {
    let folder = ScratchDirectory::new("restore_unknown");
    let text = format!(
        "[restore]\nschema = 3\ninstallation = {HERE}\nheld = yes\nowner_pid = 1\nowner_started = 2\n\
         taskbar_state_before = 0\ntaskbar_state_applied = 1\nfuture = kept\n"
    );
    let path = folder.write("shell-restore.ini", text.as_bytes());
    let mut file = RestoreFile::new(path.clone());
    assert!(matches!(file.read(HERE), RecordRead::Newer(_)));
    file.write_release(HERE, LastEnd::Crash, 1_791_801_667).expect("released");
    let after = std::fs::read_to_string(&path).expect("read");
    assert!(after.contains("future = kept") && after.contains("schema = 3"), "{after}");
    assert!(after.contains("held = no"), "{after}");
}
