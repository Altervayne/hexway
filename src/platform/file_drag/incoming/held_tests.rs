//! What a drop takes hold of before it returns to the program it came from.

// -- Windows Imports --
use windows::Win32::System::Ole::{CF_HDROP, DROPEFFECT_COPY};

// -- Crate Imports --
use super::incoming_tests::{NO_KEYS, answered, data, list, target};
use super::{take_dropped_files, take_file_drag, take_held_files};
use crate::config::scratch::ScratchDirectory;

#[test]
fn a_file_its_program_deletes_after_the_drop_is_held_before_that_returns() {
    let scratch = ScratchDirectory::new("dropped_held");
    let theirs = scratch.write("photo.png", b"the picture");
    assert!(theirs.starts_with(std::env::temp_dir()), "{}", theirs.display());
    let gone = scratch.path.join("gone.png").display().to_string();
    let (files, _) = data(CF_HDROP.0, Some(list(&[&theirs.display().to_string(), &gone, "C:\\Windows\\explorer.exe"])));
    let target = target();
    answered(&target, "enter", &files, (DROPEFFECT_COPY, NO_KEYS));
    assert!(take_held_files().is_empty(), "a drag alone holds nothing");
    answered(&target, "drop", &files, (DROPEFFECT_COPY, NO_KEYS));
    std::fs::remove_file(&theirs).expect("deleted as the drop returns");
    let mut held = take_held_files();
    assert_eq!(held.iter().map(|held| &held.path).collect::<Vec<_>>(), [&theirs]);
    let mut read = String::new();
    std::io::Read::read_to_string(&mut held[0].file, &mut read).expect("read");
    assert_eq!((read.as_str(), take_held_files().len()), ("the picture", 0));
    take_file_drag();
    take_dropped_files();
}
