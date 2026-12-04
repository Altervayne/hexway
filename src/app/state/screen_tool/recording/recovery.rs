//! Recordings a crash cut short, found at the next start. A recording is
//! written as a fragmented MP4 under its partial name, so a file cut off
//! mid-way still plays up to its last whole fragment. At the start, each
//! partial in the recordings folders that holds its header, its movie box
//! and at least one whole fragment is renamed to its real name, never
//! replacing a file, and the chip names the newest. A partial that plays
//! nothing is left as it is and never offered; one a recorder still holds
//! open cannot be renamed and is left too, and one the person discarded is
//! never saved. Once renamed it is no partial, so no start offers it twice.
//! An edited recording's export partial is never taken for a recording: a
//! leftover one is removed, unless something still holds it open, as an
//! export in another Hexway does. The folders are read off the UI thread
//! (`recovery_worker`).

// -- Std Imports --
use std::fs::File;
use std::io::{self, Read, Seek, SeekFrom};
use std::path::{Path, PathBuf};
use std::time::SystemTime;

// -- Crate Imports --
use super::record_file::{DISCARDED_EXTENSION, discarded_name};
use crate::platform::{MoveRefused, rename_keeping_others};
use crate::screen_tools::{FileKind, MAXIMUM_SUFFIX, is_export_partial, numbered_name};

/// The whole fragments a fragmented MP4 holds, read box by box from its
/// headers alone: none unless its file type and movie boxes come whole, and
/// a box cut short ends the count.
pub(super) fn whole_fragments(file: &mut (impl Read + Seek)) -> io::Result<u32> {
    let length = file.seek(SeekFrom::End(0))?;
    let (mut typed, mut movie, mut fragment_open, mut fragments) = (false, false, false, 0);
    let mut at = 0;
    while at + 8 <= length {
        file.seek(SeekFrom::Start(at))?;
        let mut header = [0; 8];
        file.read_exact(&mut header)?;
        let small = u32::from_be_bytes([header[0], header[1], header[2], header[3]]);
        let (size, header_length) = match small {
            // A box that runs to the end of the file.
            0 => (length - at, 8),
            1 if at + 16 <= length => {
                let mut large = [0; 8];
                file.read_exact(&mut large)?;
                (u64::from_be_bytes(large), 16)
            }
            1 => break,
            size => (u64::from(size), 8),
        };
        if size < header_length || at.checked_add(size).is_none_or(|end| end > length) {
            break;
        }
        match &header[4..8] {
            b"ftyp" => typed = true,
            b"moov" => movie = true,
            b"moof" => fragment_open = true,
            b"mdat" if fragment_open => (fragment_open, fragments) = (false, fragments + 1),
            _ => {}
        }
        at += size;
    }
    Ok(if typed && movie { fragments } else { 0 })
}

/// Whether the partial at `path` plays at least one whole fragment.
fn plays(path: &Path) -> bool {
    File::open(path).and_then(|mut file| whole_fragments(&mut file)).is_ok_and(|fragments| fragments > 0)
}

/// Rename each playable partial in `folder` to the first free real name;
/// the files saved, with when each was last written. A partial the person
/// discarded, marked so or renamed so, is never saved: it and its mark are
/// removed, quietly, once nothing holds them.
pub(super) fn recover_partials(folder: &Path) -> Vec<(PathBuf, SystemTime)> {
    let Ok(entries) = std::fs::read_dir(folder) else {
        return Vec::new();
    };
    let partial = FileKind::Recording.partial_extension();
    let mut saved = Vec::new();
    for path in entries.filter_map(|entry| entry.ok().map(|entry| entry.path())) {
        if path.extension().is_some_and(|extension| extension == DISCARDED_EXTENSION) {
            // Its partial, when there is one, removes it below.
            if !path.with_extension(partial).exists() {
                let _ = std::fs::remove_file(&path);
            }
            continue;
        }
        let is_partial = path.extension().is_some_and(|extension| extension == partial) && path.is_file();
        let Some(stem) = path.file_stem().map(|stem| stem.to_string_lossy().into_owned()).filter(|_| is_partial) else {
            continue;
        };
        if discarded_name(&path).exists() {
            if std::fs::remove_file(&path).is_ok() {
                let _ = std::fs::remove_file(discarded_name(&path));
            }
            continue;
        }
        if !plays(&path) {
            continue;
        }
        let written = path.metadata().and_then(|metadata| metadata.modified()).unwrap_or(SystemTime::UNIX_EPOCH);
        for number in 1..=MAXIMUM_SUFFIX {
            let real = folder.join(numbered_name(&stem, number, FileKind::Recording.extension()));
            match rename_keeping_others(&path, &real) {
                Ok(()) => saved.push((real, written)),
                Err(MoveRefused::NameTaken) => continue,
                // Held open, or refused: left for a later start.
                Err(MoveRefused::Failed(_)) => {}
            }
            break;
        }
    }
    saved
}

/// Remove each export partial in `folder` that nothing holds open: one an
/// export still writes cannot be removed, and waits for a later start.
fn sweep_exports(folder: &Path) {
    let Ok(entries) = std::fs::read_dir(folder) else {
        return;
    };
    for path in entries.filter_map(|entry| entry.ok().map(|entry| entry.path())) {
        let named = path.file_name().is_some_and(|name| is_export_partial(&name.to_string_lossy()));
        if named && path.is_file() {
            let _ = std::fs::remove_file(&path);
        }
    }
}

/// The files saved in every one of `folders`, oldest first, once their
/// leftover export partials are swept.
pub(super) fn recover_folders(folders: &[PathBuf]) -> Vec<PathBuf> {
    folders.iter().for_each(|folder| sweep_exports(folder));
    let mut saved: Vec<(PathBuf, SystemTime)> = folders.iter().flat_map(|folder| recover_partials(folder)).collect();
    saved.sort_by_key(|(_, written)| *written);
    saved.into_iter().map(|(path, _)| path).collect()
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::{recover_folders, recover_partials, whole_fragments};
    use crate::config::scratch::ScratchDirectory;
    use std::io::Cursor;

    /// A box of `kind` holding `body` bytes.
    fn mp4_box(kind: &[u8; 4], body: usize) -> Vec<u8> {
        let mut bytes = ((body + 8) as u32).to_be_bytes().to_vec();
        bytes.extend_from_slice(kind);
        bytes.resize(body + 8, 0);
        bytes
    }

    fn file(boxes: &[(&[u8; 4], usize)]) -> Vec<u8> {
        boxes.iter().flat_map(|(kind, body)| mp4_box(kind, *body)).collect()
    }

    fn fragments(bytes: Vec<u8>) -> u32 {
        whole_fragments(&mut Cursor::new(bytes)).expect("a cursor reads")
    }

    const HEAD: [(&[u8; 4], usize); 2] = [(b"ftyp", 16), (b"moov", 600)];

    #[test]
    fn a_partial_plays_only_with_its_header_its_movie_and_a_whole_fragment() {
        let one = file(&[HEAD[0], HEAD[1], (b"moof", 100), (b"mdat", 4000)]);
        assert_eq!(fragments(one.clone()), 1);
        let mut cut = one.clone();
        cut.extend(file(&[(b"moof", 100), (b"mdat", 4000)]));
        cut.truncate(cut.len() - 10);
        assert_eq!(fragments(cut), 1, "a fragment cut short does not count");
        assert_eq!(fragments(file(&HEAD)), 0, "a header with no fragment plays nothing");
        assert_eq!(fragments(file(&[HEAD[0], (b"moof", 100), (b"mdat", 4000)])), 0, "no movie box");
        assert_eq!(fragments(file(&[HEAD[0], HEAD[1], (b"moof", 100)])), 0, "a fragment with no media");
        assert_eq!(fragments(one[..one.len() - 1].to_vec()), 0, "its only media cut short");
        assert_eq!(fragments(Vec::new()), 0, "an empty file");
        let mut large = file(&[HEAD[0], HEAD[1], (b"moof", 10)]);
        large.extend_from_slice(&1u32.to_be_bytes());
        large.extend_from_slice(b"mdat");
        large.extend_from_slice(&40u64.to_be_bytes());
        large.resize(large.len() + 24, 0);
        assert_eq!(fragments(large.clone()), 1, "a 64-bit size reads");
        large.pop();
        assert_eq!(fragments(large), 0, "a 64-bit box cut short");
        assert_eq!(fragments(file(&[HEAD[0], HEAD[1], (b"mdat", 4000)])), 0, "media with no fragment box");
        let mut huge = file(&[HEAD[0], HEAD[1], (b"moof", 10)]);
        huge.extend_from_slice(&1u32.to_be_bytes());
        huge.extend_from_slice(b"mdat");
        huge.extend_from_slice(&[0xFF; 8]);
        assert_eq!(fragments(huge), 0, "a size near the top of the range ends the walk, never wraps");
    }

    #[test]
    fn only_a_playable_partial_is_saved_under_its_free_real_name_and_never_offered_twice() {
        let scratch = ScratchDirectory::new("recording_recovery");
        let playable = file(&[HEAD[0], HEAD[1], (b"moof", 100), (b"mdat", 4000)]);
        scratch.write("Screen Recording 1.hexsnap-recording", &playable);
        scratch.write("Screen Recording 2.hexsnap-recording", &file(&HEAD));
        scratch.write("Screen Recording 2.mp4", b"another video");
        scratch.write("Screen Recording 3.hexsnap-recording", &playable);
        scratch.write("Screen Recording 3.mp4", b"taken");
        scratch.write("Screenshot.hexsnap-partial", &playable);
        scratch.write("Screen Recording 4 (edited).hexsnap-export", &playable);
        let mut saved: Vec<String> = recover_partials(&scratch.path)
            .into_iter()
            .map(|(path, _)| path.file_name().expect("a name").to_string_lossy().into_owned())
            .collect();
        saved.sort();
        assert_eq!(saved, ["Screen Recording 1.mp4", "Screen Recording 3 (2).mp4"]);
        assert_eq!(std::fs::read(scratch.path.join("Screen Recording 1.mp4")).expect("saved"), playable);
        assert_eq!(std::fs::read(scratch.path.join("Screen Recording 3.mp4")).expect("kept"), b"taken", "never replaced");
        assert!(scratch.path.join("Screen Recording 2.hexsnap-recording").exists(), "one that plays nothing stays as it is");
        assert!(scratch.path.join("Screenshot.hexsnap-partial").exists(), "a still's partial is not a recording");
        assert!(scratch.path.join("Screen Recording 4 (edited).hexsnap-export").exists(), "an export's partial is never recovered");
        assert!(recover_partials(&scratch.path).is_empty(), "nothing is offered twice");
    }

    #[test]
    fn the_sweep_removes_only_export_partials_that_nothing_holds() {
        use std::os::windows::fs::OpenOptionsExt;
        let scratch = ScratchDirectory::new("recording_recovery_exports");
        let playable = file(&[HEAD[0], HEAD[1], (b"moof", 100), (b"mdat", 4000)]);
        let left = scratch.write("Clip (edited).hexsnap-export", &playable);
        let open = scratch.write("Clip (edited) (2).hexsnap-export", &playable);
        let recording = scratch.write("Clip.hexsnap-recording", &playable);
        let still = scratch.write("Shot.hexsnap-partial", b"png");
        let video = scratch.write("Clip.mp4", b"a video");
        // Shared for reading and writing but not for deleting, as a writer holds it.
        let held = std::fs::OpenOptions::new().read(true).share_mode(1 | 2).open(&open).expect("held");
        let saved = recover_folders(std::slice::from_ref(&scratch.path));
        drop(held);
        assert!(!left.exists(), "a leftover export partial goes");
        assert!(open.exists(), "one still open stays for a later start");
        assert_eq!(saved, [scratch.path.join("Clip (2).mp4")], "the recording's partial is recovered as ever");
        assert!(!recording.exists() && still.exists() && video.exists());
    }

    #[test]
    fn a_discarded_partial_marked_or_renamed_never_comes_back_as_a_video_and_goes_quietly() {
        let scratch = ScratchDirectory::new("recording_recovery_discarded");
        let playable = file(&[HEAD[0], HEAD[1], (b"moof", 100), (b"mdat", 4000)]);
        let marked = scratch.write("Screen Recording 1.hexsnap-recording", &playable);
        let mark = scratch.write("Screen Recording 1.hexsnap-discarded", b"");
        let renamed = scratch.write("Screen Recording 2.hexsnap-discarded", &playable);
        assert!(recover_partials(&scratch.path).is_empty(), "never saved as a video");
        assert!(!scratch.path.join("Screen Recording 1.mp4").exists() && !scratch.path.join("Screen Recording 2.mp4").exists());
        for gone in [marked, mark, renamed] {
            assert!(!gone.exists(), "{} removed", gone.display());
        }
    }
}
