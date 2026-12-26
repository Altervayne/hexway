//! What the history's tests share: captures as programs write them, and a
//! keeper over a store in a scratch folder with keys that are not the
//! account's.

// -- Std Imports --
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::AtomicBool;
use std::time::Instant;

// -- Crate Imports --
use super::history_clock::Moment;
use super::history_keeper::{HistoryKeeper, Terms};
use crate::config::HistoryStore;
use crate::config::hexboard_test_store::{KEYS, files_under};
use crate::config::scratch::ScratchDirectory;
use crate::hexboard::{Item, Limits, drop_files, html_format};
use crate::platform::{Capture, CapturedFormat, ClipboardFormat, WatchRules, rename_never_replacing};

/// 2026-12-20 at 12:26:40 UTC, in milliseconds.
pub(super) const NOW: u64 = 1_797_769_600_000;
pub(super) const LIMITS: Limits = Limits { max_items: 500, max_age_days: 30, max_total_bytes: 512 << 20 };
pub(super) static UNHURRIED: AtomicBool = AtomicBool::new(false);

/// Rules that keep every kind, up to 16 MB an item.
pub(super) fn rules() -> Arc<WatchRules> {
    let most_item_bytes = 16 << 20;
    Arc::new(WatchRules { keep_rich: true, keep_images: true, keep_files: true, most_item_bytes, ..WatchRules::default() })
}

/// This moment, on a PC whose clock shows `utc`.
pub(super) fn at(utc: u64) -> Moment {
    Moment { utc, run: Instant::now() }
}

pub(super) fn folder(scratch: &ScratchDirectory) -> PathBuf {
    scratch.path.join("Hexboard").join("store")
}

pub(super) fn store(folder: &Path) -> HistoryStore {
    HistoryStore::new(folder.to_owned(), Box::new(KEYS), rename_never_replacing)
}

/// A keeper on a disk with room, without the right to record.
pub(super) fn keeper(folder: &Path) -> HistoryKeeper {
    HistoryKeeper::open(folder.to_owned(), store(folder), |_| Some(u64::MAX), at(NOW))
}

pub(super) fn recording(folder: &Path) -> HistoryKeeper {
    recording_at(folder, at(NOW))
}

pub(super) fn recording_at(folder: &Path, moment: Moment) -> HistoryKeeper {
    let mut keeper = HistoryKeeper::open(folder.to_owned(), store(folder), |_| Some(u64::MAX), moment);
    assert!(keeper.take_right(moment));
    keeper
}

pub(super) fn wide(text: &str) -> Vec<u8> {
    text.encode_utf16().flat_map(u16::to_le_bytes).collect()
}

pub(super) fn of(formats: &[(ClipboardFormat, &[u8])]) -> Capture {
    let mut capture = Capture::default();
    let read = |(format, bytes): &(ClipboardFormat, &[u8])| CapturedFormat { format: *format, bytes: bytes.to_vec() };
    capture.formats = formats.iter().map(read).collect();
    capture
}

pub(super) fn sourced(mut capture: Capture, source: &str) -> Capture {
    capture.source = Some(source.to_owned());
    capture
}

pub(super) fn too_large(mut capture: Capture, format: ClipboardFormat) -> Capture {
    capture.too_large.push(format);
    capture
}

pub(super) fn text(text: &str) -> Capture {
    of(&[(ClipboardFormat::Text, &wide(text))])
}

/// The files at `paths`, as Explorer copies them.
pub(super) fn files(paths: &[&str]) -> Capture {
    let paths: Vec<Vec<u16>> = paths.iter().map(|path| path.encode_utf16().collect()).collect();
    of(&[(ClipboardFormat::Files, &drop_files::build(&paths).expect("a block"))])
}

/// An "HTML Format" block whose copied part is `fragment`.
pub(super) fn html(fragment: &str) -> Vec<u8> {
    let (before, after) = ("<html><body>", "</body></html>");
    let html = [before, fragment, after].concat();
    let fragment = before.len()..before.len() + fragment.len();
    html_format::build(&html_format::Document { html: &html, fragment }).expect("the range fits")
}

/// A 32-bit bitmap with an alpha channel, bottom row first, every pixel the
/// straight colour `bgra`.
pub(super) fn bitmap(width: u32, height: u32, bgra: [u8; 4]) -> Vec<u8> {
    let mut bytes = vec![0; 124];
    let mut put = |at: usize, value: u32| bytes[at..at + 4].copy_from_slice(&value.to_le_bytes());
    put(0, 124);
    put(4, width);
    put(8, height);
    put(12, 1 | 32 << 16);
    put(16, 3);
    for (at, mask) in [(40, 0x00FF_0000), (44, 0x0000_FF00), (48, 0x0000_00FF), (52, 0xFF00_0000)] {
        put(at, mask);
    }
    bytes.extend(bgra.repeat(width as usize * height as usize));
    bytes
}

pub(super) fn ingest(keeper: &mut HistoryKeeper, captures: Vec<Capture>, limits: Limits, moment: Moment) {
    let rules = || Some(rules());
    keeper.ingest(captures, &Terms { rules: &rules, limits, at: moment, hurry: &UNHURRIED });
}

pub(super) fn take(keeper: &mut HistoryKeeper, capture: Capture, now: u64) {
    ingest(keeper, vec![capture], LIMITS, at(now));
}

pub(super) fn items(keeper: &HistoryKeeper) -> Vec<Item> {
    keeper.model().listed.items().to_vec()
}

pub(super) fn heads(keeper: &HistoryKeeper) -> Vec<String> {
    items(keeper).into_iter().map(|item| item.head).collect()
}

pub(super) fn blobs(scratch: &ScratchDirectory) -> usize {
    files_under(&folder(scratch)).iter().filter(|(name, _)| name.ends_with(".hbi")).count()
}
