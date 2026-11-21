//! What an editor's save does to the history, on the `snap-edit` worker.
//! Done over the capture's file keeps an order a cut anywhere leaves
//! readable: the partial and what it is, the master of the entry's next
//! thumbnail revision, the record that points the entry at the file to
//! come with that revision, its new size and the edit's time, the replace,
//! then the older masters burnt. A replace that fails puts back what the
//! entry had, its file read once more, and takes the new master away; a cut
//! before the burn leaves masters below the entry's revision, which its
//! next check burns. A clipboard-only entry takes the master and the record
//! without a file, once the clipboard holds the edit. What the entry has is
//! read from its store first, so an earlier edit's revision and mark carry
//! on. Keep both leaves the capture's entry as it was: the new file gets its
//! own master here and its own entry from the app.

// -- Std Imports --
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

// -- Crate Imports --
use super::super::screen_tool::write_history_master;
use super::edit_worker::{Expected, WriteFailure, Written, check, drop_partial, stage, swap};
use crate::app::module_history::file_facts;
use crate::config::CaptureMode;
use crate::config::module_history::{
    BurnEvent, EditedFacts, EntryBody, EntryId, EntryUpdate, FileReference, SpoolRecord, burn_masters, master_path,
    next_order, read_history, write_record,
};
use crate::platform::{ImagePixels, rename_never_replacing};

/// An entry that follows an edit of its image.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct EntryFollow {
    /// The folder of Hexsnap's store.
    pub(super) folder: PathBuf,
    pub(super) id: EntryId,
    /// What the entry had before the edit; its file is read when needed.
    pub(super) was: EditedFacts,
}

/// A new entry for an edited image written beside the capture's file.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct NewEntry {
    pub(super) folder: PathBuf,
    pub(super) id: EntryId,
    /// When its id was made, in seconds since 1970 UTC.
    pub(super) created: i64,
    pub(super) mode: CaptureMode,
}

/// What a save does to the history.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) enum EntryEdit {
    Follow(EntryFollow),
    Beside(NewEntry),
}

/// A step of a save an entry follows, just done, in their order.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub(super) enum EditStep {
    Staged,
    Master,
    Recorded,
    Replaced,
    Burnt,
}

/// Replace `target`, while it is still `expected`, with `png`, the encoding
/// of `image`, entry `entry` following it; `step` hears each step done.
pub(super) fn replace_noted(
    target: &Path,
    expected: Option<Expected>,
    (image, png): (&ImagePixels, &[u8]),
    entry: &EntryFollow,
    step: &mut impl FnMut(EditStep),
) -> Result<Written, WriteFailure> {
    let (partial, identity) = stage(target, png)?;
    step(EditStep::Staged);
    if let Err(refused) = check(target, expected) {
        drop_partial(&partial);
        return Err(refused);
    }
    let entry = &fresh(entry);
    let file = FileReference { path: target.to_path_buf(), ..file_facts(&partial) };
    let recorded = raise(entry, image, Some(file), step);
    if let Err(failure) = swap(&partial, target, expected) {
        if recorded {
            record(entry, &EditedFacts { file: Some(file_facts(target)), ..entry.was.clone() });
            let master = master_path(&entry.folder, &entry.id, entry.was.rev + 1);
            if let Err(error) = std::fs::remove_file(master) {
                eprintln!("hexway: the thumbnail of an edit that was not saved stays until its entry's next edit ({error})");
            }
        }
        return Err(failure);
    }
    step(EditStep::Replaced);
    burn_masters(&entry.folder, &entry.id, &BurnEvent::RevRaised { to: entry.was.rev + 1 });
    step(EditStep::Burnt);
    Ok(Written { path: target.to_path_buf(), identity })
}

/// A clipboard-only entry follows `image`, the edit of the image it keeps,
/// once the clipboard holds it; the image itself and its size follow
/// through the history's writer.
pub(super) fn follow_kept(entry: &EntryFollow, image: &ImagePixels) {
    let entry = &fresh(entry);
    raise(entry, image, None, &mut |_| {});
    burn_masters(&entry.folder, &entry.id, &BurnEvent::RevRaised { to: entry.was.rev + 1 });
}

/// `entry` with what it has now, as its store reads, so an earlier edit's
/// mark and revision are never lost; as given when it cannot be read.
fn fresh(entry: &EntryFollow) -> EntryFollow {
    let since = SystemTime::now().duration_since(UNIX_EPOCH).unwrap_or_default();
    let read = read_history(&entry.folder, i64::try_from(since.as_secs()).unwrap_or(i64::MAX));
    let was = match read.as_ref().map(|read| read.entry(&entry.id).map(|found| &found.body)) {
        Ok(Some(EntryBody::Screenshot(shot))) => {
            EditedFacts { file: None, size: (shot.width, shot.height), rev: shot.thumb_rev, at: shot.edited }
        }
        Ok(_) => entry.was.clone(),
        Err(error) => {
            eprintln!("hexway: the Hexsnap history could not be read before an edit ({error}); the entry follows what was known");
            entry.was.clone()
        }
    };
    EntryFollow { was, ..entry.clone() }
}

/// The master of new entry `entry`, from `image` written beside.
pub(super) fn keep_beside(entry: &NewEntry, image: &ImagePixels) {
    if let Err(error) = write_history_master(image.clone(), &entry.folder, &entry.id, 0) {
        eprintln!("hexway: the edited image's history thumbnail was not written ({error})");
    }
}

/// Write `entry`'s master of its next revision from `image`, then the
/// record that gives it the edit, at `file` when it has one. Returns
/// whether the record was written.
fn raise(entry: &EntryFollow, image: &ImagePixels, file: Option<FileReference>, step: &mut impl FnMut(EditStep)) -> bool {
    let rev = entry.was.rev + 1;
    if let Err(error) = write_history_master(image.clone(), &entry.folder, &entry.id, rev) {
        eprintln!("hexway: the edited image's history thumbnail was not written ({error})");
    }
    step(EditStep::Master);
    let since = SystemTime::now().duration_since(UNIX_EPOCH).unwrap_or_default();
    let at = i64::try_from(since.as_secs()).ok();
    let recorded = record(entry, &EditedFacts { file, size: (image.width(), image.height()), rev, at });
    step(EditStep::Recorded);
    recorded
}

/// Write the record that gives `entry` the `facts`; whether it was written.
fn record(entry: &EntryFollow, facts: &EditedFacts) -> bool {
    let Some(update) = EntryUpdate::edited(&entry.id, facts) else {
        eprintln!("hexway: a Hexsnap history entry cannot name its file, so it does not follow the edit");
        return false;
    };
    let since = SystemTime::now().duration_since(UNIX_EPOCH).unwrap_or_default();
    let order = next_order(u64::try_from(since.as_millis()).unwrap_or(u64::MAX));
    match write_record(&entry.folder, &SpoolRecord::update(&update, order), rename_never_replacing) {
        Ok(_) => true,
        Err(error) => {
            eprintln!("hexway: a Hexsnap history record was not written ({error}); its entry does not follow the edit");
            false
        }
    }
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::super::edit_worker::{Expected, WriteFailure, look};
    use super::{EditStep, EntryFollow, NewEntry, follow_kept, keep_beside, replace_noted};
    use crate::app::module_history::file_facts;
    use crate::config::CaptureMode;
    use crate::config::module_history::{
        BurnEvent, EditedFacts, EntryBody, EntryId, FileState, HistoryEntry, Screenshot, SpoolRecord, burn_masters,
        master_path, next_order, read_history, write_master, write_record,
    };
    use crate::config::scratch::ScratchDirectory;
    use crate::platform::{ComApartment, ImagePixels, ReplaceRefused, encode_image, rename_never_replacing};
    use std::path::Path;
    use std::time::{SystemTime, UNIX_EPOCH};

    const STEPS: [EditStep; 5] = [EditStep::Staged, EditStep::Master, EditStep::Recorded, EditStep::Replaced, EditStep::Burnt];

    fn now() -> i64 {
        i64::try_from(SystemTime::now().duration_since(UNIX_EPOCH).unwrap().as_secs()).unwrap()
    }

    fn image() -> ImagePixels {
        ImagePixels::new(3, 2, vec![0x40; 24]).expect("a 3 x 2 image")
    }

    /// A store in `scratch` holding a screenshot of `target` at revision 1,
    /// its master beside it; the entry's follow.
    fn noted(scratch: &ScratchDirectory, target: Option<&Path>) -> EntryFollow {
        let (folder, id) = (scratch.path.join("history"), EntryId::from_parts(now(), 1, 1).unwrap());
        let shot = Screenshot {
            mode: CaptureMode::Region,
            width: 8,
            height: 6,
            file: target.map(file_facts),
            payload: None,
            edited: None,
            thumb_rev: 1,
        };
        let entry = HistoryEntry { id: id.clone(), created: now(), body: EntryBody::Screenshot(shot) };
        write_record(&folder, &SpoolRecord::add(&entry, next_order(1)), rename_never_replacing).expect("added");
        write_master(&folder, &id, 1, b"\x89PNG the raw capture").expect("master");
        EntryFollow { folder, id, was: EditedFacts { file: None, size: (8, 6), rev: 1, at: None } }
    }

    fn shot_of(entry: &EntryFollow) -> Screenshot {
        let read = read_history(&entry.folder, now()).expect("read");
        match &read.entry(&entry.id).expect("the entry").body {
            EntryBody::Screenshot(shot) => shot.clone(),
            other => panic!("not a screenshot: {other:?}"),
        }
    }

    fn masters(entry: &EntryFollow) -> Vec<u32> {
        (0..4).filter(|rev| master_path(&entry.folder, &entry.id, *rev).exists()).collect()
    }

    fn is_png(path: &Path) -> bool {
        std::fs::read(path).expect("read").starts_with(b"\x89PNG")
    }

    #[test]
    fn a_save_cut_after_any_step_leaves_no_master_below_the_read_revision_after_the_next_check() {
        let _apartment = ComApartment::enter_multithreaded();
        let png = encode_image(&image()).expect("encoded");
        for cut in STEPS {
            let scratch = ScratchDirectory::new("snap_edit_history_cut");
            let target = scratch.write("shot.png", b"the raw capture");
            let entry = noted(&scratch, Some(&target));
            let expected = Some(look(&target));
            let run = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
                let _ = replace_noted(&target, expected, (&image(), &png), &entry, &mut |done| assert_ne!(done, cut, "cut"));
            }));
            assert!(run.is_err(), "no cut after {cut:?}");
            let (replaced, recorded) = (matches!(cut, EditStep::Replaced | EditStep::Burnt), cut >= EditStep::Recorded);
            assert_eq!(is_png(&target), replaced, "the file after {cut:?}");
            let shot = shot_of(&entry);
            assert_eq!((shot.thumb_rev, shot.width), if recorded { (2, 3) } else { (1, 8) }, "the entry after {cut:?}");
            assert_eq!(shot.edited.is_some(), recorded);
            let state = if shot.file == Some(file_facts(&target)) { FileState::Present } else { FileState::Changed { now_at: None } };
            burn_masters(&entry.folder, &entry.id, &BurnEvent::Checked { state, rev: shot.thumb_rev });
            assert!(masters(&entry).iter().all(|rev| *rev >= shot.thumb_rev), "after {cut:?}: {:?}", masters(&entry));
            // A record ahead of its file reads as a changed file: the check
            // burns its revision too, and the thumbnail is made again.
            let kept = cut == EditStep::Master || replaced;
            assert_eq!(masters(&entry).contains(&2), kept, "the new master after {cut:?}");
        }
    }

    #[test]
    fn a_whole_save_points_the_entry_at_the_file_and_burns_the_raw_thumbnail() {
        let _apartment = ComApartment::enter_multithreaded();
        let scratch = ScratchDirectory::new("snap_edit_history_whole");
        let target = scratch.write("shot.png", b"the raw capture");
        let entry = noted(&scratch, Some(&target));
        let png = encode_image(&image()).expect("encoded");
        let mut steps = Vec::new();
        let written = replace_noted(&target, Some(look(&target)), (&image(), &png), &entry, &mut |done| steps.push(done));
        assert_eq!(written.expect("replaced").path, target);
        assert_eq!(steps, STEPS, "in order");
        let shot = shot_of(&entry);
        assert_eq!((shot.file, shot.thumb_rev, (shot.width, shot.height)), (Some(file_facts(&target)), 2, (3, 2)));
        assert_eq!(masters(&entry), [2], "the raw capture's thumbnail is gone");
    }

    #[test]
    fn a_failed_replace_puts_the_entry_back_and_takes_its_new_master_away() {
        use std::os::windows::fs::OpenOptionsExt;
        let _apartment = ComApartment::enter_multithreaded();
        let scratch = ScratchDirectory::new("snap_edit_history_failed");
        let target = scratch.write("shot.png", b"the raw capture");
        let entry = noted(&scratch, Some(&target));
        let png = encode_image(&image()).expect("encoded");
        let held = std::fs::OpenOptions::new().read(true).share_mode(0).open(&target).expect("held");
        let failed = replace_noted(&target, Some(look(&target)), (&image(), &png), &entry, &mut |_| {});
        drop(held);
        assert_eq!(failed.map(|_| ()), Err(WriteFailure::Replace(ReplaceRefused::InUse)));
        let shot = shot_of(&entry);
        assert_eq!((shot.thumb_rev, shot.width, shot.edited), (1, 8, None), "the corrective record");
        assert_eq!(shot.file, Some(file_facts(&target)));
        assert_eq!(masters(&entry), [1]);
        assert_eq!(std::fs::read(&target).expect("read"), b"the raw capture");
    }

    #[test]
    fn an_entry_known_from_before_an_earlier_edit_follows_what_its_store_holds_now() {
        use crate::config::module_history::EntryUpdate;
        use std::os::windows::fs::OpenOptionsExt;
        let _apartment = ComApartment::enter_multithreaded();
        let scratch = ScratchDirectory::new("snap_edit_history_fresh");
        let target = scratch.write("shot.png", b"the raw capture");
        let mut entry = noted(&scratch, Some(&target));
        let earlier = now() - 100;
        let facts = EditedFacts { file: None, size: (8, 6), rev: 1, at: Some(earlier) };
        let update = EntryUpdate::edited(&entry.id, &facts).expect("an update");
        write_record(&entry.folder, &SpoolRecord::update(&update, next_order(2)), rename_never_replacing).expect("edited");
        entry.was = EditedFacts { file: None, size: (8, 6), rev: 0, at: None };
        let png = encode_image(&image()).expect("encoded");
        let held = std::fs::OpenOptions::new().read(true).share_mode(0).open(&target).expect("held");
        let failed = replace_noted(&target, Some(look(&target)), (&image(), &png), &entry, &mut |_| {});
        drop(held);
        assert!(failed.is_err());
        let shot = shot_of(&entry);
        assert_eq!((shot.thumb_rev, shot.edited), (1, Some(earlier)), "the corrective record keeps the earlier edit");
        assert_eq!(masters(&entry), [1], "its master was never written over");
        follow_kept(&entry, &image());
        assert_eq!((shot_of(&entry).thumb_rev, masters(&entry)), (2, vec![2]), "the next revision, not the known one's");
    }

    #[test]
    fn a_refused_replace_writes_nothing_to_the_history() {
        let scratch = ScratchDirectory::new("snap_edit_history_refused");
        let target = scratch.write("shot.png", b"the raw capture");
        let entry = noted(&scratch, Some(&target));
        let refused = replace_noted(&target, Some(Expected::Missing), (&image(), b"png"), &entry, &mut |_| {});
        assert!(matches!(refused, Err(WriteFailure::Refused(_))));
        assert_eq!((shot_of(&entry).thumb_rev, masters(&entry)), (1, vec![1]));
    }

    #[test]
    fn a_clipboard_only_entry_follows_with_a_master_and_keep_both_masters_the_new_entry() {
        let _apartment = ComApartment::enter_multithreaded();
        let scratch = ScratchDirectory::new("snap_edit_history_kept");
        let entry = noted(&scratch, None);
        follow_kept(&entry, &image());
        let shot = shot_of(&entry);
        assert_eq!((shot.thumb_rev, shot.width, shot.file), (2, 3, None));
        assert_eq!(masters(&entry), [2]);
        let id = EntryId::from_parts(now(), 1, 2).unwrap();
        let beside = NewEntry { folder: entry.folder.clone(), id: id.clone(), created: now(), mode: CaptureMode::Region };
        keep_beside(&beside, &image());
        assert!(master_path(&entry.folder, &id, 0).exists());
        assert_eq!(masters(&entry), [2], "the capture's entry stays as it was");
    }
}
