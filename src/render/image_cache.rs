//! The GPU images every window on the device draws (Start, the bars, the
//! window list surface, the status panel, Settings), kept by key in one
//! byte-counted cache that drops the least recently used past its budget. A
//! key can be drawn by more than one window, so a window lets go only of the
//! keys it alone asked for. It lives inside the render device,
//! so a rebuilt device starts empty and no bitmap of a lost device is ever
//! drawn; a key missing here is simply asked for again. Keys whose image will
//! not come are marked, so drawing knows to stand something in for them
//! rather than show them loading. The cache is generic over what it holds, so
//! its bookkeeping is tested without a GPU.

/// The most bytes of image the cache holds.
const BUDGET_BYTES: usize = 24 * 1024 * 1024;

/// One cached image.
struct Cached<Bitmap> {
    key: u64,
    bitmap: Bitmap,
    width: u32,
    height: u32,
    /// Its picture has a plate of its own (`icon_plate`).
    plated: bool,
    /// When it was last drawn or stored, by a counter.
    used: u64,
}

impl<Bitmap> Cached<Bitmap> {
    fn bytes(&self) -> usize {
        self.width as usize * self.height as usize * 4
    }
}

/// Images by key, least recently used dropped first.
pub(super) struct ImageCache<Bitmap> {
    entries: Vec<Cached<Bitmap>>,
    budget: usize,
    clock: u64,
    /// Keys whose image will not come, until stored or forgotten.
    failed: Vec<u64>,
}

impl<Bitmap: Clone> ImageCache<Bitmap> {
    pub(super) fn new() -> ImageCache<Bitmap> {
        ImageCache::with_budget(BUDGET_BYTES)
    }

    fn with_budget(budget: usize) -> ImageCache<Bitmap> {
        ImageCache {
            entries: Vec::new(),
            budget,
            clock: 0,
            failed: Vec::new(),
        }
    }

    /// Store `bitmap` under `key`, replacing an older one, then drop the
    /// least recently used past the budget, never the one just stored.
    pub(super) fn insert(&mut self, key: u64, bitmap: Bitmap, width: u32, height: u32) {
        self.clock += 1;
        self.failed.retain(|failed| *failed != key);
        self.entries.retain(|entry| entry.key != key);
        self.entries.push(Cached {
            key,
            bitmap,
            width,
            height,
            plated: false,
            used: self.clock,
        });
        while self.held_bytes() > self.budget && self.entries.len() > 1 {
            let Some(oldest) = self
                .entries
                .iter()
                .enumerate()
                .filter(|(_, entry)| entry.key != key)
                .min_by_key(|(_, entry)| entry.used)
                .map(|(index, _)| index)
            else {
                break;
            };
            self.entries.remove(oldest);
        }
    }

    /// The image under `key` and its size in pixels, marked as used.
    pub(super) fn get(&mut self, key: u64) -> Option<(Bitmap, u32, u32)> {
        self.clock += 1;
        let clock = self.clock;
        let entry = self.entries.iter_mut().find(|entry| entry.key == key)?;
        entry.used = clock;
        Some((entry.bitmap.clone(), entry.width, entry.height))
    }

    /// Note whether the image under `key` has a plate of its own.
    pub(super) fn note_plated(&mut self, key: u64, plated: bool) {
        if let Some(entry) = self.entries.iter_mut().find(|entry| entry.key == key) {
            entry.plated = plated;
        }
    }

    pub(super) fn is_plated(&self, key: u64) -> bool {
        self.entries.iter().any(|entry| entry.key == key && entry.plated)
    }

    pub(super) fn contains(&self, key: u64) -> bool {
        self.entries.iter().any(|entry| entry.key == key)
    }

    /// Drop the images under `keys`.
    pub(super) fn remove(&mut self, keys: &[u64]) {
        self.entries.retain(|entry| !keys.contains(&entry.key));
    }

    /// Mark `key` as an image that will not come.
    pub(super) fn mark_failed(&mut self, key: u64) {
        if !self.failed.contains(&key) {
            self.failed.push(key);
        }
    }

    pub(super) fn is_failed(&self, key: u64) -> bool {
        self.failed.contains(&key)
    }

    /// Forget every mark: each image may come after all.
    pub(super) fn forget_failed(&mut self) {
        self.failed.clear();
    }

    /// Forget the marks of `keys` alone.
    pub(super) fn forget_failed_of(&mut self, keys: &[u64]) {
        self.failed.retain(|key| !keys.contains(key));
    }

    fn held_bytes(&self) -> usize {
        self.entries.iter().map(Cached::bytes).sum()
    }
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::ImageCache;

    #[test]
    fn the_least_recently_used_goes_first_past_the_budget() {
        // Room for two 16 x 16 images.
        let mut cache: ImageCache<char> = ImageCache::with_budget(2 * 16 * 16 * 4);
        cache.insert(1, 'a', 16, 16);
        cache.insert(2, 'b', 16, 16);
        assert_eq!(cache.get(1).map(|(bitmap, ..)| bitmap), Some('a'));
        cache.insert(3, 'c', 16, 16);
        assert!(cache.contains(1));
        assert!(!cache.contains(2), "the least recently used went");
        assert!(cache.contains(3));
    }

    #[test]
    fn an_image_larger_than_the_budget_still_stays_alone() {
        let mut cache: ImageCache<char> = ImageCache::with_budget(100);
        cache.insert(1, 'a', 16, 16);
        cache.insert(2, 'b', 16, 16);
        assert!(!cache.contains(1));
        assert!(cache.contains(2));
    }

    #[test]
    fn a_key_is_replaced_in_place() {
        let mut cache: ImageCache<char> = ImageCache::new();
        cache.insert(1, 'a', 8, 8);
        cache.insert(2, 'b', 8, 8);
        cache.insert(1, 'z', 8, 8);
        assert_eq!(cache.get(1).map(|(bitmap, ..)| bitmap), Some('z'));
        assert_eq!(cache.entries.len(), 2);
    }

    #[test]
    fn dropping_some_images_keeps_the_others() {
        let mut cache: ImageCache<char> = ImageCache::new();
        cache.insert(1, 'a', 8, 8);
        cache.insert(2, 'b', 8, 8);
        cache.remove(&[1, 3]);
        assert!(!cache.contains(1));
        assert!(cache.contains(2));
    }

    #[test]
    fn letting_go_of_start_s_leftovers_keeps_what_a_bar_and_the_tray_draw() {
        // Start asked for 1 to 4 and shows 2; a bar draws 3, the tray 9. What
        // Start alone asked for is 1 and 4.
        let mut cache: ImageCache<char> = ImageCache::new();
        cache.insert(1, 'a', 8, 8);
        cache.insert(3, 'c', 8, 8);
        cache.insert(9, 't', 8, 8);
        cache.remove(&[1, 4]);
        assert!(!cache.contains(1));
        assert!(cache.contains(3), "the bar's icon stays");
        assert!(cache.contains(9), "the tray's picture stays");
    }

    #[test]
    fn a_failed_mark_holds_through_a_drop_and_goes_when_the_image_comes() {
        let mut cache: ImageCache<char> = ImageCache::new();
        cache.mark_failed(7);
        cache.mark_failed(7);
        cache.remove(&[7]);
        assert!(cache.is_failed(7));
        cache.insert(7, 'a', 8, 8);
        assert!(!cache.is_failed(7), "an image stored is no longer failed");
        cache.mark_failed(8);
        cache.forget_failed();
        assert!(!cache.is_failed(8));
    }

    #[test]
    fn forgetting_some_marks_keeps_the_others() {
        let mut cache: ImageCache<char> = ImageCache::new();
        cache.mark_failed(1);
        cache.mark_failed(2);
        cache.forget_failed_of(&[1, 3]);
        assert!(!cache.is_failed(1));
        assert!(cache.is_failed(2));
    }
}
