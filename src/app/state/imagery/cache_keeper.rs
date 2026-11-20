//! What the icon cache worker holds: the pack's index, read once when the
//! worker starts, and when its next save is due. Lookups that arrive
//! together are read in one pass over the file; an icon drawn from the pack
//! is marked used today. A pack written under another Windows build or
//! another app theme may hold icons drawn differently from what their
//! sources give now, so it is set aside and the pack starts empty; the old
//! file is replaced at the first save. The theme is read again before each
//! save: once it changed under the session, the pack is neither read nor
//! written until the next start, so no file mixes the two themes.

// -- Std Imports --
use std::path::PathBuf;
use std::time::{Duration, Instant};

// -- Crate Imports --
use super::super::icon_trace::cache_lines;
use super::cache_source::CacheSource;
use super::save_schedule::SaveSchedule;
use crate::config::{ICON_PACK_CAP, IconPack, NewIcon, PackEnvironment, PackNotSaved};
use crate::platform::ImagePixels;

/// Reads whether the apps use the light theme now.
pub(super) type ThemeReader = Box<dyn Fn() -> bool + Send>;

/// What the UI thread asks of the icon cache.
pub(in crate::app::state) enum CacheInput {
    /// The icon under `key`, of `source`; the answer carries `generation`
    /// back.
    LookUp { key: u64, source: u64, generation: u64 },
    /// Keep `image`, read from `source` for a box of `pixels`, under `key`.
    Store { key: u64, source: CacheSource, pixels: u32, image: ImagePixels },
}

/// The icon cache's answer to one lookup: the pixels, or `None` for a miss.
pub(in crate::app::state) struct CacheAnswer {
    pub(in crate::app::state) key: u64,
    pub(in crate::app::state) generation: u64,
    pub(in crate::app::state) found: Option<ImagePixels>,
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
        CacheKeeper { pack, schedule: SaveSchedule::default(), light_theme: environment.light_theme, theme_now, set_aside: false }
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
                CacheInput::Store { .. } if self.set_aside => {}
                CacheInput::Store { key, source, pixels, image } => {
                    let (width, height) = (image.width(), image.height());
                    let icon = NewIcon {
                        source_hash: source.hash,
                        kind: source.kind,
                        pixels,
                        stamp: [0, 0],
                        width,
                        height,
                        bytes: Box::new(image),
                        day: today,
                    };
                    stored |= self.pack.store(key, icon);
                }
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
        let answers = lookups
            .into_iter()
            .map(|(key, held, generation)| {
                let found = read
                    .iter()
                    .find(|pixels| held && pixels.key == key)
                    .and_then(|pixels| ImagePixels::new(pixels.width, pixels.height, pixels.bytes.clone()));
                if found.is_some() {
                    self.pack.touch(key, today);
                }
                CacheAnswer { key, generation, found }
            })
            .collect();
        if stored || (!had_changes && self.pack.has_changes()) {
            self.schedule.changed(now);
        }
        answers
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
}
