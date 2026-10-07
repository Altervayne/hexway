//! `trust.ini`: reading it, saving into it through the shipped sequence, and
//! the rule that only this file, never `settings.ini`, carries trust.

// -- Crate Imports --
use super::{TrustFile, load_trust, save_trust};
use crate::config::scratch::ScratchDirectory;

const FINGERPRINT: &str = "1d7c816ed654c98655c1691c89bd541ec468a78aa6e90710a53c20c0c17de050";
const OTHER: &str = "e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855";

#[test]
fn a_record_is_trusted_only_at_its_trusted_fingerprint() {
    let scratch = ScratchDirectory::new("trust-read");
    let path = scratch.write(
        "trust.ini",
        format!(
            "; mine\n[trust]\nCommand.C3 = {FINGERPRINT}\nroutine.r1 = not-a-fingerprint\n\
             tile.t1 = {}\n",
            FINGERPRINT.to_uppercase()
        )
        .as_bytes(),
    );
    let trust = load_trust(Some(&path));
    assert!(trust.trusts("command.c3", FINGERPRINT));
    assert!(!trust.trusts("command.c3", OTHER), "an edit makes it ask");
    assert!(!trust.trusts("routine.r1", FINGERPRINT));
    assert!(
        !trust.trusts("tile.t1", FINGERPRINT),
        "fingerprints are lower case"
    );
    assert_eq!(
        load_trust(Some(&scratch.path.join("absent.ini"))),
        TrustFile::default()
    );
}

#[test]
fn trust_saves_keep_the_file_and_take_no_save_point() {
    let scratch = ScratchDirectory::new("trust-save");
    let path = scratch.path.join("Local").join("Hexway").join("trust.ini");
    save_trust(&path, &[("command.c3".to_owned(), FINGERPRINT.to_owned())]).unwrap();
    let written = std::fs::read_to_string(&path).unwrap();
    assert!(written.starts_with("; Hexway trust"));
    assert!(written.contains(&format!("[trust]\r\ncommand.c3 = {FINGERPRINT}\r\n")));

    let edited = written.replace("; Hexway trust", "; my own comment\r\n; Hexway trust");
    std::fs::write(&path, &edited).unwrap();
    save_trust(
        &path,
        &[
            ("command.c3".to_owned(), OTHER.to_owned()),
            ("Routine.R1".to_owned(), FINGERPRINT.to_owned()),
        ],
    )
    .unwrap();
    let trust = load_trust(Some(&path));
    assert!(trust.trusts("command.c3", OTHER));
    assert!(!trust.trusts("command.c3", FINGERPRINT));
    assert!(trust.trusts("routine.r1", FINGERPRINT));
    let saved = std::fs::read_to_string(&path).unwrap();
    assert!(saved.starts_with("; my own comment"));
    let folder = path.parent().unwrap();
    let names: Vec<String> = std::fs::read_dir(folder)
        .unwrap()
        .filter_map(Result::ok)
        .map(|entry| entry.file_name().to_string_lossy().into_owned())
        .collect();
    assert_eq!(names, ["trust.ini"], "no save point, no temporary file");
}

#[test]
fn an_unreadable_trust_file_is_never_saved_over() {
    let scratch = ScratchDirectory::new("trust-unreadable");
    let damaged = b"[trust]\ncommand.c3 = caf\xE9\n";
    let path = scratch.write("trust.ini", damaged);
    let saved = save_trust(&path, &[("command.c3".to_owned(), FINGERPRINT.to_owned())]);
    assert!(saved.is_err());
    assert_eq!(std::fs::read(&path).unwrap(), damaged);
}

#[test]
fn a_bad_entry_is_refused_before_anything_is_written() {
    let scratch = ScratchDirectory::new("trust-bad-entry");
    let path = scratch.path.join("trust.ini");
    assert!(save_trust(&path, &[("command.c3".to_owned(), "short".to_owned())]).is_err());
    assert!(!path.exists());
}
