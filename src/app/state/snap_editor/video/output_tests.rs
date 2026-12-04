//! By hand: a copy of the real recording named by `HEXWAY_TRIAL_CLIP_1080`,
//! in a scratch folder, is exported with a cut and kept beside it twice,
//! then exported over itself while a player holds it open and its history
//! entry follows. Each file must land under its own name, the recording's
//! entry must take the export's length, its edit and its next thumbnail
//! revision, and no partial may be left. One line is printed.
//!
//! ```text
//! $env:HEXWAY_TRIAL_CLIP_1080='C:\clips\1080.mp4'; cargo test --release a_kept_and_a_replaced_export -- --ignored --nocapture --test-threads=1
//! ```

// -- Std Imports --
use std::path::PathBuf;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

// -- Crate Imports --
use super::super::edit_worker::look;
use super::export_tests::{names, outcome_of, request};
use super::export_worker::{ExportJob, ExportOutcome};
use super::history::RecordingFollow;
use super::output::OutputTo;
use super::player::Player;
use crate::app::module_history::file_facts;
use crate::config::module_history::{
    EntryBody, EntryId, HistoryEntry, Recording, Sound, SpoolRecord, next_order, read_history, write_record,
};
use crate::config::scratch::ScratchDirectory;
use crate::platform::{ComApartment, ExportSource, WorkerPoster, rename_never_replacing, start_media};
use crate::screen_tools::Document;

#[test]
#[ignore = "exports a copy of the clip named by HEXWAY_TRIAL_CLIP_1080 three times; run by hand"]
fn a_kept_and_a_replaced_export_land_under_their_names_with_no_partial_left() {
    let Some(clip) = std::env::var_os("HEXWAY_TRIAL_CLIP_1080").map(PathBuf::from).filter(|path| path.is_file()) else {
        println!("output skipped: HEXWAY_TRIAL_CLIP_1080 names no file");
        return;
    };
    let scratch = ScratchDirectory::new("export_output_by_hand");
    let copy = scratch.path.join("Screen Recording.mp4");
    std::fs::copy(&clip, &copy).expect("the clip is copied");
    let facts = {
        let _apartment = ComApartment::enter_multithreaded();
        let media = start_media().expect("Media Foundation starts");
        let facts = ExportSource::open(&copy).expect("the copy opens").facts();
        drop(media);
        facts
    };
    let mut document = Document::new_video(facts.width, facts.height, facts.duration_ms).expect("a video document");
    document.cut(facts.duration_ms / 5, facts.duration_ms * 3 / 10).expect("a cut");

    let keep = || OutputTo::KeepBoth { folder: scratch.path.clone(), stem: "Screen Recording (edited)".to_owned() };
    let mut kept = Vec::new();
    for _ in 0..2 {
        let outcome = outcome_of(&ExportJob::start(request(&copy, keep(), &document), WorkerPoster::nowhere()).expect("starts"));
        let ExportOutcome::Saved { path, .. } = outcome else { panic!("{outcome:?}") };
        kept.push(path.file_name().expect("a name").to_string_lossy().into_owned());
    }
    assert_eq!(kept, ["Screen Recording (edited).mp4", "Screen Recording (edited) (2).mp4"], "numbered, never replaced");

    let now = i64::try_from(SystemTime::now().duration_since(UNIX_EPOCH).expect("after 1970").as_secs()).expect("in range");
    let (folder, id) = (scratch.path.join("history"), EntryId::from_parts(now, 1, 1).expect("an id"));
    let recording = Recording {
        file: Some(file_facts(&copy)),
        width: Some(facts.width),
        height: Some(facts.height),
        duration_ms: Some(facts.duration_ms),
        sound: Sound::System,
        recovered: true,
        edited: None,
        thumb_rev: 0,
    };
    let entry = HistoryEntry { id: id.clone(), created: now, body: EntryBody::Recording(recording) };
    write_record(&folder, &SpoolRecord::add(&entry, next_order(1)), rename_never_replacing).expect("noted");
    let player = Player::start(copy.clone(), (640, 360), WorkerPoster::nowhere()).expect("a player");
    let deadline = Instant::now() + Duration::from_secs(10);
    while player.state().facts.is_none() {
        assert!(Instant::now() < deadline, "the player opens the copy");
        std::thread::sleep(Duration::from_millis(10));
    }
    let mut asked = request(&copy, OutputTo::Replace { target: copy.clone(), expected: look(&copy) }, &document);
    (asked.release, asked.entry) = (Some(player.release_handle()), Some(RecordingFollow { folder: folder.clone(), id: id.clone() }));
    let begun = Instant::now();
    let outcome = outcome_of(&ExportJob::start(asked, WorkerPoster::nowhere()).expect("starts"));
    let ExportOutcome::Saved { path, exported } = outcome else { panic!("{outcome:?}") };
    assert_eq!(path, copy, "the recording's own name");
    assert!(player.state().released, "the player let go first");

    let read = read_history(&folder, now + 60).expect("the history reads");
    let EntryBody::Recording(replaced) = &read.entry(&id).expect("the entry").body else { panic!("a recording") };
    let size = std::fs::metadata(&copy).expect("the replaced file").len();
    assert_eq!(replaced.file.as_ref().map(|file| file.size), Some(size), "the file as it now is");
    assert_eq!((replaced.duration_ms, replaced.thumb_rev, replaced.recovered), (Some(exported.duration_ms), 1, false));
    assert!(replaced.edited.is_some());
    let left = names(&scratch.path);
    assert_eq!(left, ["Screen Recording (edited) (2).mp4", "Screen Recording (edited).mp4", "Screen Recording.mp4", "history"], "no partial");
    println!(
        "output kept={kept:?} replaced_ms={} source_ms={} size={size} source_size={} replace_seconds={:.1}",
        exported.duration_ms,
        facts.duration_ms,
        std::fs::metadata(&clip).expect("the clip").len(),
        begun.elapsed().as_secs_f64(),
    );
}
