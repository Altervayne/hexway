//! What the store's tests share: keys that mark and check what they seal
//! without the system, a store in a scratch folder, and items to put in it.

use super::sealer::{KeyKeeper, KeyRefused, MadeKey, SealError, Sealer};
use super::{CrashPoint, HistoryStore, SIMULATED_CRASH, StoredFormat};
use crate::config::held_images::rename_for_tests;
use crate::config::scratch::ScratchDirectory;
use crate::hexboard::{Item, Kind};
use crate::sha256::sha256;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU8, Ordering};

/// 2026-12-20 at 12:26:40 UTC, in milliseconds.
pub(super) const NOW: u64 = 1_797_769_600_000;
/// Every private word the tests store holds this.
pub(crate) const SECRET: &str = "Zebra-Secret";
const CHECK_BYTES: usize = 16;

/// Keys of one test account: a wrapped key is the account's number then the
/// key, one byte each, and only that account unwraps it.
#[derive(Clone, Copy)]
pub(crate) struct TestKeys {
    pub(super) account: u8,
    /// Whether a sealer hides what it seals. One that does not proves that
    /// the search for plain text finds it.
    pub(super) hides: bool,
    /// The error unwrapping gives, as a system that does not answer.
    pub(super) unavailable: Option<u32>,
}

pub(crate) const KEYS: TestKeys = TestKeys { account: 1, hides: true, unavailable: None };

pub(super) struct TestSealer {
    key: u8,
    hides: bool,
}

/// A sealer of the fixed key 7, for the codecs alone.
pub(super) fn sealer() -> TestSealer {
    TestSealer { key: 7, hides: true }
}

impl TestSealer {
    fn check(&self, plain: &[u8], context: &[u8]) -> Vec<u8> {
        let parts = [&[self.key][..], &(context.len() as u64).to_le_bytes(), context, plain].concat();
        sha256(&parts)[..CHECK_BYTES].to_vec()
    }

    fn mask(&self, bytes: &[u8]) -> Vec<u8> {
        bytes.iter().map(|byte| if self.hides { byte ^ 0xA5 } else { *byte }).collect()
    }
}

impl Sealer for TestSealer {
    fn seal(&self, plain: &[u8], context: &[u8]) -> Result<Vec<u8>, SealError> {
        Ok([self.mask(plain), self.check(plain, context)].concat())
    }

    fn open(&self, sealed: &[u8], context: &[u8]) -> Result<Vec<u8>, SealError> {
        let at = sealed.len().checked_sub(CHECK_BYTES).ok_or(SealError::NotAuthentic)?;
        let plain = self.mask(&sealed[..at]);
        if self.check(&plain, context) == sealed[at..] { Ok(plain) } else { Err(SealError::NotAuthentic) }
    }
}

impl KeyKeeper for TestKeys {
    fn make(&self) -> Result<MadeKey, u32> {
        static LAST: AtomicU8 = AtomicU8::new(0);
        let key = LAST.fetch_add(1, Ordering::Relaxed);
        Ok(MadeKey { wrapped: vec![self.account, key], sealer: Box::new(TestSealer { key, hides: self.hides }) })
    }

    fn unwrap(&self, wrapped: &[u8]) -> Result<Box<dyn Sealer>, KeyRefused> {
        match (self.unavailable, wrapped) {
            (Some(code), _) => Err(KeyRefused::Failed(code)),
            (None, [account, key]) if *account == self.account => Ok(Box::new(TestSealer { key: *key, hides: self.hides })),
            _ => Err(KeyRefused::Lost),
        }
    }
}

/// The store folder of `scratch`.
pub(super) fn folder(scratch: &ScratchDirectory) -> PathBuf {
    scratch.path.join("Hexboard").join("store")
}

pub(super) fn store_with(scratch: &ScratchDirectory, keys: TestKeys) -> HistoryStore {
    HistoryStore::new(folder(scratch), Box::new(keys), rename_for_tests)
}

pub(super) fn store(scratch: &ScratchDirectory) -> HistoryStore {
    store_with(scratch, KEYS)
}

/// A text item used at `used`, with private words in every text field.
pub(super) fn item(used: u64) -> Item {
    Item {
        id: 0,
        kind: Kind::Text,
        key: sha256(&used.to_le_bytes()),
        copied: used,
        used,
        copies: 1,
        source: Some(format!("{SECRET}.exe")),
        pinned: false,
        bytes: 5,
        head: format!("{SECRET} head {used}"),
        names: vec![format!("{SECRET}.txt")],
        dimensions: None,
    }
}

pub(super) fn formats(used: u64) -> Vec<StoredFormat> {
    vec![StoredFormat::Text(format!("{SECRET} body {used}"))]
}

/// Store and list an item used at `used`; its id.
pub(super) fn ingest(store: &mut HistoryStore, used: u64) -> u64 {
    let thumbnail = format!("{SECRET} thumbnail");
    let added = store.add_blob(item(used), Some(thumbnail.as_bytes()), &formats(used), NOW).expect("the blob is written");
    let id = added.id;
    store.save(NOW, |contents| contents.push_front(added)).expect("the index is written");
    id
}

/// The `used` of every listed item, in order.
pub(super) fn listed(store: &mut HistoryStore) -> Vec<u64> {
    store.load(NOW).entries.iter().map(|entry| entry.item.used).collect()
}

pub(super) fn blob_path(folder: &Path, id: u64) -> PathBuf {
    folder.join("items").join(format!("{id:016x}.hbi"))
}

/// The name a damaged item's file takes in place of `blob`.
pub(super) fn set_aside(blob: &Path) -> PathBuf {
    let extension = "bad";
    blob.with_extension(extension)
}

/// Flip a bit of the byte at `at` from the end of the file at `path`.
pub(super) fn damage(path: &Path, from_end: usize) {
    let mut bytes = std::fs::read(path).unwrap();
    let at = bytes.len() - from_end;
    bytes[at] ^= 1;
    std::fs::write(path, bytes).unwrap();
}

/// Every file under `folder`, by its path from there, and its bytes.
pub(crate) fn files_under(folder: &Path) -> Vec<(String, Vec<u8>)> {
    let mut found = Vec::new();
    let mut folders = vec![folder.to_owned()];
    while let Some(next) = folders.pop() {
        for entry in std::fs::read_dir(next).into_iter().flatten() {
            let path = entry.unwrap().path();
            if path.is_dir() {
                folders.push(path);
            } else {
                let name = path.strip_prefix(folder).unwrap().to_str().unwrap().replace('\\', "/");
                found.push((name, std::fs::read(&path).unwrap()));
            }
        }
    }
    found.sort();
    found
}

/// The files under `folder` that hold the private words, in UTF-8 or UTF-16,
/// or name them.
pub(crate) fn files_with_the_secret(folder: &Path) -> Vec<String> {
    let wide: Vec<u8> = SECRET.encode_utf16().flat_map(u16::to_le_bytes).collect();
    let holds = |bytes: &[u8], part: &[u8]| bytes.windows(part.len()).any(|window| window == part);
    let private = |(name, bytes): &(String, Vec<u8>)| {
        name.contains(SECRET) || holds(bytes, SECRET.as_bytes()) || holds(bytes, &wide)
    };
    files_under(folder).into_iter().filter(private).map(|(name, _)| name).collect()
}

/// Run `run` with a crash set at `point`; it must stop there.
pub(super) fn crashed(point: CrashPoint, run: impl FnOnce()) {
    SIMULATED_CRASH.set(Some(point));
    let result = std::panic::catch_unwind(std::panic::AssertUnwindSafe(run));
    SIMULATED_CRASH.set(None);
    assert!(result.is_err(), "no crash at {point:?}");
}
