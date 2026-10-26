//! `[media] place_centered` and its older name `place_centred`: either
//! reads, the older one winning when both are written and neither ever
//! reported unknown; every write sets the new name and takes the older one
//! out, every reset takes both, and a lock quotes the line as written.

use crate::config::diagnostic::DiagnosticKind;
use crate::config::settings::SettingsStore;
use crate::config::{CentredMediaPlace, Edit, SettingKey, reload_config_file, reset_operations, store_from_text};

/// The place a `[media]` section of `keys` reads, and whether any key of it
/// was reported unknown.
fn read(keys: &str) -> (Option<CentredMediaPlace>, bool) {
    let mut diagnostics = Vec::new();
    let text = format!("[media]\n{keys}");
    let store = SettingsStore::from_bytes(Some(text.as_bytes()), &mut diagnostics).expect("decodes");
    let unknown = diagnostics.iter().any(|diagnostic| matches!(diagnostic.kind, DiagnosticKind::UnknownKey { .. }));
    (store.look().media.place_centred, unknown)
}

#[test]
fn either_name_reads_and_the_older_one_wins_when_both_are_written() {
    assert_eq!(read("place_centered = end\n"), (Some(CentredMediaPlace::BarEnd), false), "the new name alone");
    assert_eq!(read("place_centred = end\n"), (Some(CentredMediaPlace::BarEnd), false), "the older name alone");
    let both = (Some(CentredMediaPlace::Left), false);
    assert_eq!(read("place_centered = end\nplace_centred = left\n"), both, "the older one wins");
    assert_eq!(read("place_centred = left\nplace_centered = end\n"), both, "whatever their order");
    assert_eq!(read("place_centred = middle\nplace_centered = end\n").0, Some(CentredMediaPlace::BarEnd), "an invalid older one gives way");
    let store = store_from_text("[media]\nplace_centered = end\nplace_centred = left\n");
    assert_eq!(store.setting_text(SettingKey::MediaPlaceCentred).as_deref(), Some("left"));
}

#[test]
fn a_write_sets_the_new_name_and_takes_the_older_one_out_and_a_reset_takes_both() {
    let store = store_from_text("[media]\nplace_centred = end\n");
    let operations = Edit::MediaPlaceCentred(CentredMediaPlace::Left).operations();
    let written = store.with_operations(&operations).expect("it applies").0;
    let lines = written.line_texts();
    assert!(lines.iter().any(|line| line == "place_centered = left"), "{lines:?}");
    assert!(!lines.iter().any(|line| line.starts_with("place_centred")), "{lines:?}");
    assert_eq!(written.look().media.place_centred, Some(CentredMediaPlace::Left));
    let both = store_from_text("[media]\nplace_centered = end\nplace_centred = end\n");
    let reset = both.with_operations(&reset_operations(SettingKey::MediaPlaceCentred)).expect("it applies").0;
    assert!(!reset.line_texts().iter().any(|line| line.starts_with("place_cent")), "{:?}", reset.line_texts());
    assert_eq!(reset.look().media.place_centred, None);
}

#[test]
fn a_locked_older_name_quotes_its_own_line_and_an_older_one_that_does_not_read_gives_way() {
    let lock_of = |text: &[u8]| {
        let config = reload_config_file(Some(text)).expect("the file reads");
        let lock = config.locks.iter().find(|lock| lock.key == SettingKey::MediaPlaceCentred).expect("it locks").clone();
        (lock.text(), lock.line_number)
    };
    assert_eq!(lock_of(b"[media]\nplace_centred = end\n"), ("[media] place_centred = end".to_owned(), 2));
    let both = b"[media]\nplace_centred = middle\nplace_centered = end\n";
    assert_eq!(lock_of(both), ("[media] place_centered = end".to_owned(), 3), "the line that sets it");
    let store = store_from_text("[media]\nplace_centred = middle\nplace_centered = end\n");
    assert_eq!(store.setting_text(SettingKey::MediaPlaceCentred).as_deref(), Some("end"));
}
