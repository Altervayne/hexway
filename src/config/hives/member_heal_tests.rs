//! A hive member whose stored app left the app list, at the file's seams:
//! the record reads clean and writes back byte for byte, an edit touches only
//! its own line, and nothing about healing adds a key. The healing itself is
//! derived on screen and never written.

use crate::config::diagnostic::{Diagnostic, DiagnosticKind};
use crate::config::hives::set_member_name;
use crate::config::settings::SettingsStore;

const STALE: &str = r"{6D809377-6AF0-444B-8957-A3773F02200E}\ArtCraft\ArtCraft.exe";

/// A hive of a member whose app an update has since renamed, and a plain one.
fn stale_hive() -> String {
    format!(
        "[hive.writing]\r\nname = Writing\r\n\
         [hive_member.writing.art]\r\norder = 1\r\napp = app:{STALE}\r\nmatch_process = artcraft.exe\r\ntitle_rule = any\r\n\
         [hive_member.writing.notes]\r\norder = 2\r\nmatch_process = notepad.exe\r\n"
    )
}

fn read(bytes: &[u8]) -> (SettingsStore, Vec<Diagnostic>) {
    let mut diagnostics = Vec::new();
    let store = SettingsStore::from_bytes(Some(bytes), &mut diagnostics).expect("decodes");
    (store, diagnostics)
}

/// Where `after` holds the one line `before` lacks, and that line.
fn inserted_line(before: &[String], after: &[String]) -> (usize, String) {
    assert_eq!(after.len(), before.len() + 1, "one line added");
    let at = (0..before.len()).find(|&at| before[at] != after[at]).unwrap_or(before.len());
    assert_eq!(&after[..at], &before[..at]);
    assert_eq!(&after[at + 1..], &before[at..], "every other line as it was");
    (at, after[at].clone())
}

#[test]
fn a_member_with_a_stale_app_reads_clean_and_writes_back_unchanged() {
    let text = stale_hive();
    let (store, diagnostics) = read(text.as_bytes());
    assert!(diagnostics.is_empty(), "{diagnostics:?}");
    let member = &store.hives()[0].members[0];
    assert_eq!(member.app.as_deref(), Some(STALE));
    assert_eq!(member.matcher.as_ref().and_then(|matcher| matcher.process.as_deref()), Some("artcraft.exe"));
    assert_eq!(store.serialise(), text.as_bytes(), "reading rewrites nothing");
}

#[test]
fn naming_a_stale_member_changes_only_its_own_line() {
    let (store, _) = read(stale_hive().as_bytes());
    let before = store.line_texts();
    let operations = set_member_name(&store.hives()[0], "art", "Deep work");
    let (edited, _) = store.with_operations(&operations).expect("applies");
    let (at, line) = inserted_line(&before, &edited.line_texts());
    assert_eq!(line, "name = Deep work");
    assert_eq!(before[at - 1], "title_rule = any", "inside its record");
    assert_eq!(edited.hives()[0].members[0].app.as_deref(), Some(STALE), "its app is not rewritten");
}

#[test]
fn a_key_a_member_does_not_know_is_reported_once_and_kept() {
    let text = stale_hive().replace("title_rule = any\r\n", "title_rule = any\r\ntarget_path = C:\\Tools\\ArtCraft\\artcraft.exe\r\n");
    let (store, diagnostics) = read(text.as_bytes());
    let unknown: Vec<&Diagnostic> = diagnostics.iter().filter(|diagnostic| matches!(diagnostic.kind, DiagnosticKind::UnknownKey { .. })).collect();
    assert_eq!((unknown.len(), diagnostics.len()), (1, 1), "{diagnostics:?}");
    assert!(store.hives()[0].members[0].is_usable(), "the member stays usable");
    let operations = set_member_name(&store.hives()[0], "art", "Deep work");
    let (edited, _) = store.with_operations(&operations).expect("applies");
    assert!(edited.line_texts().iter().any(|line| line == r"target_path = C:\Tools\ArtCraft\artcraft.exe"), "the key survives an edit");
}

#[test]
fn a_repeated_app_line_keeps_the_first_and_reports_the_later() {
    let text = stale_hive().replace("match_process = artcraft.exe\r\n", "match_process = artcraft.exe\r\napp = app:Other.App\r\n");
    let (store, diagnostics) = read(text.as_bytes());
    assert_eq!(store.hives()[0].members[0].app.as_deref(), Some(STALE));
    let repeated = diagnostics.iter().filter(|diagnostic| matches!(diagnostic.kind, DiagnosticKind::DuplicateKey { .. })).count();
    assert_eq!(repeated, 1, "{diagnostics:?}");
}

#[test]
fn line_ends_and_a_byte_order_mark_read_the_same_member() {
    let crlf = stale_hive();
    let (expected, _) = read(crlf.as_bytes());
    let lf = crlf.replace("\r\n", "\n");
    let marked = format!("\u{FEFF}{crlf}");
    for (name, text) in [("LF", lf), ("BOM", marked)] {
        let (store, diagnostics) = read(text.as_bytes());
        assert!(diagnostics.is_empty(), "{name}: {diagnostics:?}");
        assert_eq!(store.line_texts(), expected.line_texts(), "{name}");
        assert_eq!(store.hives()[0].members, expected.hives()[0].members, "{name}");
        assert_eq!(store.serialise(), crlf.as_bytes(), "{name}: written as Hexway writes it");
    }
}
