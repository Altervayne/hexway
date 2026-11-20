//! What the icon cache worker holds: the pack's index, read once when the
//! worker starts, and when its next save is due. Lookups that arrive
//! together are read in one pass over the file; an icon drawn from the pack
//! is marked used today, and its answer carries what its recheck compares
//! against: the stamp, the content hash and whether its weekly full check
//! is due. Each icon stored keeps the stamp its lane read, and its first
//! full check falls due on a day its key spreads over the week, so icons
//! stored together do not fall due together; a recheck's findings are kept
//! here too. A pack written under another Windows build or another app
//! theme may hold icons drawn differently from what their sources give now,
//! so it is set aside and the pack starts empty; the old file is replaced at
//! the first save. The theme is read again before each save: once it
//! changed under the session, the pack is neither read nor written until
//! the next start, so no file mixes the two themes.

// -- Std Imports --
use std::path::PathBuf;
use std::time::{Duration, Instant};

// -- Crate Imports --
use super::super::icon_trace::cache_lines;
use super::cache_source::CacheSource;
use super::recheck::StoredCheck;
use super::save_schedule::SaveSchedule;
use crate::config::{FULL_CHECK_DAYS, ICON_PACK_CAP, IconPack, NewIcon, PackEnvironment, PackNotSaved};
use crate::platform::ImagePixels;

/// Reads whether the apps use the light theme now.
pub(super) type ThemeReader = Box<dyn Fn() -> bool + Send>;

/// What the UI thread asks of the icon cache.
pub(in crate::app::state) enum CacheInput {
    /// The icon under `key`, of `source`; the answer carries `generation`
    /// back.
    LookUp { key: u64, source: u64, generation: u64 },
    /// Keep `image`, read from `source` for a box of `pixels`, under `key`,
    /// with the source's `stamp` as the lane that read it read it.
    Store { key: u64, source: CacheSource, pixels: u32, image: ImagePixels, stamp: [u64; 2] },
    /// The icon under `key` was checked against its source: drawn today,
    /// its stamp now `stamp` when it changed, and read again in full when
    /// `fully`.
    Checked { key: u64, stamp: Option<[u64; 2]>, fully: bool },
}

/// The icon cache's answer to one lookup: the pixels, or `None` for a miss.
pub(in crate::app::state) struct CacheAnswer {
    pub(in crate::app::state) key: u64,
    pub(in crate::app::state) generation: u64,
    pub(in crate::app::state) found: Option<ImagePixels>,
    /// For a hit, what its recheck compares against.
    pub(in crate::app::state) check: Option<StoredCheck>,
}

pub(super) struct CacheKeeper {
    pack: IconPack,
    schedule: SaveSchedule,
    /// The theme the pack's icons are drawn under.
    light_theme: bool,
    theme_now: ThemeReader,
    /// The theme changed under the session: every lookup misses, nothing
    /// is kept or saved.
    set_aside: bool,
}

impl CacheKeeper {
    /// The pack at `path` for icons drawn under `environment`, its theme
    /// read again by `theme_now`. A missing or damaged file reads as an
    /// empty pack.
    pub(super) fn open(path: PathBuf, environment: PackEnvironment, theme_now: ThemeReader) -> CacheKeeper {
        let started = Instant::now();
        let mut pack = IconPack::load(path.clone(), environment);
        let set_aside = pack.full_recheck_due();
        if set_aside {
            pack = IconPack::empty(path, environment);
        }
        cache_lines::loaded(pack.entry_count(), set_aside, started.elapsed());
        let light_theme = environment.light_theme;
        CacheKeeper { pack, schedule: SaveSchedule::default(), light_theme, theme_now, set_aside: false }
    }

    /// Keep what `inputs` store, then answer their lookups, on `today` (days
    /// since 1970-01-01) at `now`.
    pub(super) fn serve(&mut self, inputs: Vec<CacheInput>, now: Instant, today: u32) -> Vec<CacheAnswer> {
        let had_changes = self.pack.has_changes();
        let mut stored = false;
        let mut lookups = Vec::new();
        for input in inputs {
            match input {
                CacheInput::LookUp { key, source, generation } => lookups.push((key, source, generation)),
                CacheInput::Store { .. } | CacheInput::Checked { .. } if self.set_aside => {}
                CacheInput::Store { key, source, pixels, image, stamp } => {
                    let (width, height) = (image.width(), image.height());
                    let icon = NewIcon {
                        source_hash: source.hash,
                        kind: source.kind,
                        pixels,
                        stamp,
                        width,
                        height,
                        bytes: Box::new(image),
                        day: today,
                    };
                    if self.pack.store(key, icon) {
                        stored = true;
                        // Icons stored together fall due over a week, not
                        // on one start.
                        self.pack.mark_fully_checked(key, today.saturating_sub(spread(key)));
                    }
                }
                CacheInput::Checked { key, stamp, fully } => self.checked(key, stamp, fully, today),
            }
        }
        // A key held for another source is a collision: a miss.
        let lookups: Vec<(u64, bool, u64)> = lookups
            .into_iter()
            .map(|(key, source, generation)| {
                let held = !self.set_aside && self.pack.facts(key).is_some_and(|facts| facts.source_hash == source);
                (key, held, generation)
            })
            .collect();
        let held: Vec<u64> = lookups.iter().filter(|(_, held, _)| *held).map(|(key, ..)| *key).collect();
        let read = self.pack.read_pixels(&held);
        let due = if read.is_empty() { Vec::new() } else { self.pack.due_full_check(today) };
        let answers = lookups
            .into_iter()
            .map(|(key, held, generation)| {
                let found = read
                    .iter()
                    .find(|pixels| held && pixels.key == key)
                    .and_then(|pixels| ImagePixels::new(pixels.width, pixels.height, pixels.bytes.clone()));
                let check = found.as_ref().and_then(|_| self.pack.facts(key)).map(|facts| StoredCheck {
                    stamp: facts.stamp,
                    content_hash: facts.content_hash,
                    full_due: due.binary_search(&key).is_ok(),
                });
                if found.is_some() {
                    self.pack.touch(key, today);
                }
                CacheAnswer { key, generation, found, check }
            })
            .collect();
        if stored || (!had_changes && self.pack.has_changes()) {
            self.schedule.changed(now);
        }
        answers
    }

    /// The icon under `key` was checked against its source on `today`: it
    /// takes `stamp` when it changed, and its full check day when `fully`.
    fn checked(&mut self, key: u64, stamp: Option<[u64; 2]>, fully: bool, today: u32) {
        self.pack.touch(key, today);
        if let Some(stamp) = stamp
            && self.pack.facts(key).is_some_and(|facts| facts.stamp != stamp)
        {
            self.pack.restamp(key, stamp, today);
        }
        if fully {
            self.pack.mark_fully_checked(key, today);
        }
    }

    /// Whether a save is due at `now`.
    pub(super) fn save_due(&self, now: Instant) -> bool {
        !self.set_aside && self.schedule.is_due(now)
    }

    /// Save the pack when a save is due at `now`, and return how long until
    /// the next one is due, or `None` when nothing waits to be saved. A
    /// theme changed since the pack was read sets it aside instead.
    pub(super) fn save_if_due(&mut self, now: Instant, today: u32) -> Option<Duration> {
        if !self.save_due(now) {
            return self.wait(now);
        }
        if (self.theme_now)() != self.light_theme {
            self.set_aside = true;
            cache_lines::theme_changed();
            return None;
        }
        let started = Instant::now();
        let saved = self.pack.save(today, ICON_PACK_CAP);
        cache_lines::saved(&saved, started.elapsed());
        match saved {
            Ok(_) => self.schedule.saved(now),
            Err(not_saved) => {
                // A refused rename is another program holding the file for
                // a moment; only a failed write is worth saying.
                if let PackNotSaved::Unwritten(error) = &not_saved {
                    eprintln!("hexway: the icon cache could not be saved: {error}");
                }
                self.schedule.failed(now);
            }
        }
        self.wait(now)
    }

    /// How long from `now` until the next save is due, or `None` when
    /// nothing waits to be saved.
    pub(super) fn wait(&self, now: Instant) -> Option<Duration> {
        if self.set_aside { None } else { self.schedule.wait(now) }
    }

    #[cfg(test)]
    pub(super) fn entry_count(&self) -> usize {
        self.pack.entry_count()
    }

    /// The stamp and the full check day of the icon under `key`.
    #[cfg(test)]
    pub(super) fn checks(&self, key: u64) -> Option<([u64; 2], u32)> {
        self.pack.facts(key).map(|facts| (facts.stamp, facts.full_check_day))
    }
}

/// How many days before its store an icon under `key` counts as fully
/// checked: its key spreads the first full checks over the week.
pub(super) fn spread(key: u64) -> u32 {
    (key % u64::from(FULL_CHECK_DAYS)) as u32
}
