//! Forgetting what the person answered about recording: `capture` and
//! `answered` turned off in Hexboard's `settings.ini`, however often its
//! section says them, every other line kept, so the next open of the panel
//! asks again. Setup does it before it lists Hexboard as added and before it
//! takes Hexboard away, while no Hexway runs, and gives the answer back when
//! that removal is undone. It answers yes only once nothing in the file, read
//! again, says to record or that the person was asked; a file it cannot make
//! sure of is an error and is left as it was.

// -- Std Imports --
use std::path::Path;

// -- Crate Imports --
use super::keys::{HexboardKey, read_settings};
use crate::config::decode::{DecodedText, decode};
use crate::config::ini::parse;
use crate::config::settings::{Change, SaveOutcome, SaveSnapshot, SettingsPaths, StoreOperation, read_settings_bytes, save_without_save_points};
use crate::config::state_file::snapshot_with;
use crate::config::values::parse_bool;
use crate::config::write_lock::WriteLock;

/// The yes a file held before it was turned off: its bytes then, and since.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct HeldConsent {
    before: Vec<u8>,
    since: Vec<u8>,
}

/// Turn recording off in the `settings.ini` at `path` as `forget_consent`
/// does; what `give_consent_back` needs when that changed it.
pub fn hold_consent(path: &Path) -> Result<Option<HeldConsent>, String> {
    let bytes = || read_settings_bytes(path).map_err(|error| error.to_string());
    let before = bytes()?;
    forget_consent(path)?;
    let held = before.zip(bytes()?).map(|(before, since)| HeldConsent { before, since });
    Ok(held.filter(|held| held.before != held.since))
}

/// Put the file at `path` back byte for byte as it was before `held`. One that
/// changed since is left, with recording off.
pub fn give_consent_back(path: &Path, held: HeldConsent) -> Result<(), String> {
    let _lock = WriteLock::take(path).map_err(|refused| refused.to_string())?;
    let lines = readable(&held.before)?.lines.into_iter().map(|line| line.text).collect();
    save(path, &SaveSnapshot { revision: 0, bytes: held.before, lines, baseline: Some(held.since), pins: Vec::new() })
}

/// What an answer is written with.
const ANSWER: [HexboardKey; 2] = [HexboardKey::Capture, HexboardKey::Answered];

/// Whether `change` gives or takes the person's answer. It is no step of any
/// history: an Undo or a Redo never turns recording on.
pub fn is_answer(change: &Change) -> bool {
    let Change::Key { section, key, .. } = change else {
        return false;
    };
    ANSWER.iter().any(|part| section.eq_ignore_ascii_case(part.section()) && key.eq_ignore_ascii_case(part.name()))
}

/// Turn recording off and forget the answer in the `settings.ini` at `path`.
/// No file, or one that holds neither, needs nothing and is not touched.
pub fn forget_consent(path: &Path) -> Result<(), String> {
    if is_off(path)? {
        return Ok(());
    }
    let _lock = WriteLock::take(path).map_err(|refused| refused.to_string())?;
    let Some(current) = read_settings_bytes(path).map_err(|error| error.to_string())? else {
        return Ok(());
    };
    // Saving a file that does not read would start it afresh.
    let text = readable(&current)?;
    let said: Vec<HexboardKey> = ANSWER.into_iter().filter(|key| !is_key_off(&text, *key)).collect();
    // Each key in its place, or, written twice, once at its section's end.
    let off: Vec<StoreOperation> = said.iter().map(|key| key.operation("false")).collect();
    let once: Vec<StoreOperation> = said.iter().flat_map(|key| [key.removal(), key.operation("false")]).collect();
    let mut snapshot = snapshot_with(Some(current.clone()), &off, "")?;
    if !says_off(&readable(&snapshot.bytes)?) {
        snapshot = snapshot_with(Some(current), &once, "")?;
    }
    if !says_off(&readable(&snapshot.bytes)?) {
        return Err("it says to record in a part that is not read".to_owned());
    }
    save(path, &snapshot)?;
    match is_off(path)? {
        true => Ok(()),
        false => Err("the file still says to record".to_owned()),
    }
}

/// Save `snapshot` as the file at `path`, with no save point.
fn save(path: &Path, snapshot: &SaveSnapshot) -> Result<(), String> {
    let paths = SettingsPaths { settings_file: path.to_path_buf(), backup_directory: None };
    match save_without_save_points(&paths, snapshot) {
        SaveOutcome::Saved { .. } => Ok(()),
        SaveOutcome::ChangedOnDisk { .. } => Err("the file changed while it was saved".to_owned()),
        SaveOutcome::Refused(refused) => Err(format!("{refused:?}")),
        SaveOutcome::Failed(failed) => Err(format!("{failed:?}")),
    }
}

/// Whether nothing in the file at `path` says to record.
fn is_off(path: &Path) -> Result<bool, String> {
    match read_settings_bytes(path).map_err(|error| error.to_string())? {
        Some(bytes) => Ok(says_off(&readable(&bytes)?)),
        None => Ok(true),
    }
}

/// `bytes` as text; one that does not decode is an error.
fn readable(bytes: &[u8]) -> Result<DecodedText, String> {
    let text = decode(bytes).map_err(|undecodable| undecodable.to_string())?;
    match text.lines.iter().all(|line| line.is_valid()) {
        true => Ok(text),
        false => Err("part of the file does not read as text".to_owned()),
    }
}

/// Whether `text` neither says to record nor that the person was asked.
fn says_off(text: &DecodedText) -> bool {
    ANSWER.into_iter().all(|key| is_key_off(text, key))
}

/// Whether `text` does not turn `key` on, nor would once the person mends a
/// part of it that is not read, as a section with a faulty line.
fn is_key_off(text: &DecodedText, key: HexboardKey) -> bool {
    let mut faults = Vec::new();
    let settings = read_settings(&parse(text, &mut faults), &mut Vec::new());
    let on = if key == HexboardKey::Answered { settings.answered } else { settings.capture };
    !on && (faults.is_empty() || !text.lines.iter().any(|line| turns_on(&line.text, key)))
}

/// Whether `line`, taken alone, sets `key` to anything but off.
fn turns_on(line: &str, key: HexboardKey) -> bool {
    line.split_once('=').is_some_and(|(name, value)| {
        name.trim().eq_ignore_ascii_case(key.name()) && parse_bool(value.trim()) != Ok(false)
    })
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::{forget_consent, give_consent_back, hold_consent};
    use crate::config::scratch::ScratchDirectory;
    use crate::config::write_lock::WriteLock;

    #[test]
    fn recording_is_turned_off_and_every_other_line_stays() {
        let scratch = ScratchDirectory::new("hexboard_consent");
        let path = scratch.write("settings.ini", b"; mine\r\n[hexboard]\r\nschema = 1\r\n\r\n[history]\r\ncapture = yes\r\nmax_items = 40\r\n");
        forget_consent(&path).expect("off");
        let text = std::fs::read_to_string(&path).unwrap();
        assert_eq!(text, "; mine\r\n[hexboard]\r\nschema = 1\r\n\r\n[history]\r\ncapture = false\r\nmax_items = 40\r\n");
    }

    #[test]
    fn a_yes_held_comes_back_byte_for_byte_and_never_over_a_later_change() {
        let scratch = ScratchDirectory::new("hexboard_consent_held");
        let said_yes = "\u{feff}; mine\r\n[history]\ncapture = yes\nanswered = true\nmax_items = 40".as_bytes();
        let path = scratch.write("settings.ini", said_yes);
        let held = hold_consent(&path).expect("off").expect("it recorded");
        let off = std::fs::read_to_string(&path).unwrap();
        assert!(off.contains("capture = false") && off.contains("answered = false"), "both: {off:?}");
        give_consent_back(&path, held.clone()).expect("back");
        assert_eq!(std::fs::read(&path).unwrap(), said_yes);
        scratch.write("settings.ini", b"[history]\ncapture = false\n");
        assert_eq!(hold_consent(&path), Ok(None), "nothing to give back");
        assert!(give_consent_back(&path, held).is_err());
        assert_eq!(std::fs::read(&path).unwrap(), b"[history]\ncapture = false\n");
        assert_eq!(hold_consent(&scratch.path.join("none.ini")), Ok(None));
    }

    #[test]
    fn an_answer_is_forgotten_whether_it_was_yes_or_no() {
        let scratch = ScratchDirectory::new("hexboard_consent_answer");
        for (said, left) in [
            ("capture = true\r\nanswered = true\r\n", "capture = false\r\nanswered = false\r\n"),
            ("capture = false\r\nanswered = true\r\n", "capture = false\r\nanswered = false\r\n"),
            ("answered = yes\r\n", "answered = false\r\n"),
        ] {
            let path = scratch.write("settings.ini", format!("[history]\r\n{said}max_items = 40\r\n").as_bytes());
            forget_consent(&path).expect("forgotten");
            assert_eq!(std::fs::read_to_string(&path).unwrap(), format!("[history]\r\n{left}max_items = 40\r\n"), "{said:?}");
        }
        let path = scratch.write("settings.ini", b"[history]\nanswered = true\nnonsense\n");
        assert!(forget_consent(&path).is_err(), "an answer in a section that is not read");
    }

    #[test]
    fn a_file_that_does_not_record_is_not_touched_and_none_is_made() {
        let scratch = ScratchDirectory::new("hexboard_consent_none");
        let missing = scratch.path.join("Hexboard").join("settings.ini");
        forget_consent(&missing).expect("no file records nothing");
        assert!(!missing.parent().unwrap().exists());
        let off = scratch.write("settings.ini", b"[history]\nmax_items = 40\n");
        forget_consent(&off).expect("off already");
        assert_eq!(std::fs::read(&off).unwrap(), b"[history]\nmax_items = 40\n");
        assert!(!scratch.path.join("settings.ini.lock").exists());
    }

    #[test]
    fn a_file_that_cannot_be_made_sure_of_is_an_error_and_stays_as_it_was() {
        let scratch = ScratchDirectory::new("hexboard_consent_refused");
        let damaged: &[u8] = b"[history]\r\ncapture = true\r\n; \xff\xfe\x81\r\n";
        let path = scratch.write("settings.ini", damaged);
        assert!(forget_consent(&path).is_err());
        assert_eq!(std::fs::read(&path).unwrap(), damaged);
        let recording: &[u8] = b"[history]\r\ncapture = true\r\n";
        let path = scratch.write("settings.ini", recording);
        let other = WriteLock::take(&path).expect("another writer");
        assert!(forget_consent(&path).is_err());
        drop(other);
        assert_eq!(std::fs::read(&path).unwrap(), recording);
    }

    #[test]
    fn a_yes_in_a_section_that_is_not_read_is_an_error_and_a_fault_elsewhere_is_not() {
        let scratch = ScratchDirectory::new("hexboard_consent_faulted");
        for hidden in [
            "[history]\ncapture = true\nnonsense\n",
            "[history]\nnonsense\nCapture=yes\n",
            "[history\ncapture = true\n",
            "[history]\nnonsense\ncapture = true ; mine\n",
            "capture = true\n[history]\nmax_items = 40\n",
        ] {
            let path = scratch.write("settings.ini", hidden.as_bytes());
            assert!(forget_consent(&path).is_err(), "{hidden:?}");
            assert_eq!(std::fs::read_to_string(&path).unwrap(), hidden);
        }
        for off in ["[history]\ncapture = false\nnonsense\n", "[history]\n; capture = true\nnonsense\n", "[open]\nnonsense\n[history]\nmax_items = 40\n"] {
            let path = scratch.write("settings.ini", off.as_bytes());
            forget_consent(&path).expect("nothing in it records");
        }
        let path = scratch.write("settings.ini", b"[open]\r\nnonsense\r\n[history]\r\ncapture = true\r\n");
        forget_consent(&path).expect("off");
        assert_eq!(std::fs::read_to_string(&path).unwrap(), "[open]\r\nnonsense\r\n[history]\r\ncapture = false\r\n");
    }

    #[test]
    fn a_yes_written_twice_is_off_twice_and_one_no_writer_reaches_leaves_the_file() {
        let scratch = ScratchDirectory::new("hexboard_consent_twice");
        for twice in ["capture = true\r\nmax_items = 40\r\nCapture = true\r\n", "capture = false\r\nmax_items = 40\r\ncapture = yes\r\n"] {
            let path = scratch.write("settings.ini", format!("; mine\r\n[history]\r\n{twice}").as_bytes());
            forget_consent(&path).expect("off");
            let text = std::fs::read_to_string(&path).unwrap();
            assert_eq!(text, "; mine\r\n[history]\r\nmax_items = 40\r\ncapture = false\r\n", "{twice:?}");
        }
        let again = "[history]\r\ncapture = true\r\n[history]\r\ncapture = true\r\n";
        let path = scratch.write("settings.ini", again.as_bytes());
        assert!(forget_consent(&path).is_err(), "a second section of the name is not read");
        assert_eq!(std::fs::read_to_string(&path).unwrap(), again);
    }
}
