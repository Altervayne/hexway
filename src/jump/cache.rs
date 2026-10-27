//! The jump lists the menus open from: the last read of each app's, by its
//! ID in any case, so a menu opens at once from what was read before and a
//! fresh read shows at the next open. An app's list is read again at most
//! every 5 s. At most 64 apps are kept, the one asked for longest ago going
//! first.

// -- Std Imports --
use std::time::{Duration, Instant};

// -- Crate Imports --
use super::list::{JumpList, JumpTarget};

/// How long a read stands before another is sent.
const READ_AGAIN_AFTER: Duration = Duration::from_secs(5);
/// The most apps kept.
const MOST_APPS: usize = 64;

struct CachedApp {
    /// The ID, lower case.
    id: String,
    list: Option<JumpList>,
    asked: Instant,
}

/// Each app's last read jump list.
#[derive(Default)]
pub struct JumpCache {
    apps: Vec<CachedApp>,
}

impl JumpCache {
    /// Whether `id`'s list is to be read at `now`; when it is, the ask is
    /// noted, so another within 5 s is not.
    pub fn ask(&mut self, id: &str, now: Instant) -> bool {
        let key = id.to_lowercase();
        if let Some(app) = self.apps.iter_mut().find(|app| app.id == key) {
            if now.saturating_duration_since(app.asked) < READ_AGAIN_AFTER {
                return false;
            }
            app.asked = now;
            return true;
        }
        if self.apps.len() >= MOST_APPS
            && let Some(oldest) = self.apps.iter().enumerate().min_by_key(|(_, app)| app.asked).map(|(index, _)| index)
        {
            self.apps.remove(oldest);
        }
        self.apps.push(CachedApp { id: key, list: None, asked: now });
        true
    }

    /// Keep `list` as `id`'s, when `id` is still kept.
    pub fn store(&mut self, id: &str, list: JumpList) {
        let key = id.to_lowercase();
        if let Some(app) = self.apps.iter_mut().find(|app| app.id == key) {
            app.list = Some(list);
        }
    }

    /// Take the item kept as `target` off `id`'s recent and frequent items,
    /// as Windows took it off its lists.
    pub fn remove_item(&mut self, id: &str, target: &JumpTarget) {
        let key = id.to_lowercase();
        if let Some(list) = self.apps.iter_mut().find(|app| app.id == key).and_then(|app| app.list.as_mut()) {
            list.recent.retain(|item| item.target != *target);
            list.frequent.retain(|item| item.target != *target);
        }
    }

    /// `id`'s last read list.
    pub fn list(&self, id: &str) -> Option<&JumpList> {
        let key = id.to_lowercase();
        self.apps.iter().find(|app| app.id == key).and_then(|app| app.list.as_ref())
    }

    /// Every list read, by its ID in lower case.
    pub fn lists(&self) -> impl Iterator<Item = (&str, &JumpList)> {
        self.apps.iter().filter_map(|app| Some((app.id.as_str(), app.list.as_ref()?)))
    }
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::{JumpCache, MOST_APPS};
    use crate::jump::list::{JumpItem, JumpList, JumpTarget};
    use std::time::{Duration, Instant};

    fn list(title: &str) -> JumpList {
        let item = JumpItem { title: title.to_owned(), target: JumpTarget::Item(Vec::new()), icon: None };
        JumpList { recent: vec![item], ..JumpList::default() }
    }

    #[test]
    fn an_app_s_list_is_read_again_at_most_every_five_seconds_and_kept_meanwhile() {
        let now = Instant::now();
        let mut cache = JumpCache::default();
        assert!(cache.ask("App.Id", now), "a first read");
        assert!(cache.list("app.id").is_none(), "nothing read yet");
        cache.store("APP.ID", list("first"));
        assert_eq!(cache.list("App.Id"), Some(&list("first")), "any case");
        assert!(!cache.ask("app.id", now + Duration::from_millis(4999)), "read moments ago");
        assert!(cache.ask("app.id", now + Duration::from_secs(5)));
        assert_eq!(cache.list("app.id"), Some(&list("first")), "the last read stands until the next arrives");
        cache.store("app.id", list("second"));
        assert_eq!(cache.list("app.id"), Some(&list("second")));
        let often = JumpItem { title: "often".to_owned(), target: JumpTarget::Item(Vec::new()), icon: None };
        let kept = JumpItem { title: "kept".to_owned(), target: JumpTarget::Item(vec![1]), icon: None };
        cache.store("app.id", JumpList { frequent: vec![often, kept.clone()], ..list("second") });
        cache.remove_item("APP.id", &JumpTarget::Item(Vec::new()));
        let left = cache.list("app.id").map(|list| (list.recent.len(), list.frequent.clone()));
        assert_eq!(left, Some((0, vec![kept])), "a removed item goes from both lists at once");
    }

    #[test]
    fn the_app_asked_for_longest_ago_goes_first() {
        let now = Instant::now();
        let mut cache = JumpCache::default();
        for index in 0..MOST_APPS {
            cache.ask(&format!("app{index}"), now + Duration::from_secs(index as u64));
            cache.store(&format!("app{index}"), list("kept"));
        }
        cache.ask("newcomer", now + Duration::from_secs(1000));
        assert!(cache.list("app0").is_none(), "the oldest went");
        assert!(cache.list("app1").is_some());
        cache.store("app0", list("late"));
        assert!(cache.list("app0").is_none(), "a late read for an app no longer kept is dropped");
    }
}
