//! The `jump-lists` worker: other apps' jump lists, read off the UI thread
//! since the shell's lists and link objects are COM calls that can wait. A
//! window button's first hover asks for its app's list, and so does its
//! menu; each app's last read is kept, so a menu opens at once from it and a
//! fresh read shows at the next open. Recent and frequent items are read at
//! most every 5 s; the app's own file is read again only when its time or
//! size changed or it could not be read whole, the worker keeping what it
//! read last (`KeptFiles`). An item taken off
//! Windows' list goes here too, and comes off the kept list once Windows
//! took it. Answers come back as plain data, and Start is handed every list
//! read each time they change while it shows, and at each open. The trace
//! says where each app's ID came from.

// -- Std Imports --
use std::sync::Arc;
use std::time::Instant;

// -- Crate Imports --
use super::super::AppState;
use crate::app::request_worker::{OutcomeQueue, RequestWorker, ServeOrder, outcome_queue, take_outcomes};
use crate::app::windows::app_lookup::{IdSource, jump_list_id};
use crate::error::Error;
use crate::jump::{CustomCategory, JumpCache, JumpItem, JumpList, JumpTarget, KeptFiles, SectionRules, jump_sections};
use crate::platform::{
    CustomStamp, RecentKind, SystemEvent, WindowHandle, custom_stamp, presenting_known, read_custom, read_recent,
    remove_recent, trace_jump_list,
};
use crate::ui::StartJumpList;

/// The most items read of each of Windows' lists, as many as it shows.
const MOST_RECENT: u32 = 10;

/// What the worker is asked: an app's list, or one item taken off it, for
/// the app named `app`.
pub(in crate::app) enum JumpRequest {
    Read { id: String },
    Remove { id: String, app: String, target: JumpTarget },
}

pub(in crate::app) enum JumpOutcome {
    Read { id: String, list: JumpList },
    Removed { id: String, app: String, target: JumpTarget, taken: bool },
}

/// One item the open menu shows, and whether it can be taken off its list.
pub(super) struct ShownItem {
    pub(super) item: JumpItem,
    pub(super) removable: bool,
}

/// The open menu's jump list: its app's ID and name, its items by the place
/// its rows name them by, and each "more" row's items by place.
#[derive(Default)]
pub(super) struct OpenJumpMenu {
    pub(super) id: String,
    pub(super) app: String,
    pub(super) items: Vec<ShownItem>,
    pub(super) more: Vec<Vec<u16>>,
}

/// The worker, its answers, each app's last read, the button hovered last,
/// and the open menu's jump list.
pub(in crate::app) struct JumpLists {
    pub(in crate::app) worker: RequestWorker<JumpRequest>,
    outcomes: OutcomeQueue<JumpOutcome>,
    pub(super) cache: JumpCache,
    hovered: Option<(WindowHandle, u64)>,
    /// The menu it shows in: its bar and button, and what it shows.
    pub(super) menu: Option<(WindowHandle, u64, OpenJumpMenu)>,
    /// The recent or frequent item run last: its app's ID and name, and
    /// what it runs, for the chip's Remove should it not open.
    pub(super) last_run: Option<(String, String, JumpTarget)>,
}

/// Serve one request, keeping each app's own file by its stamp in `files`.
fn serve(request: JumpRequest, files: &mut KeptFiles<CustomStamp, Vec<CustomCategory>>) -> JumpOutcome {
    let id = match request {
        JumpRequest::Read { id } => id,
        JumpRequest::Remove { id, app, target } => {
            let taken = remove_recent(&id, &target);
            return JumpOutcome::Removed { id, app, target, taken };
        }
    };
    let custom = files.kept(&id, custom_stamp(&id)).unwrap_or_else(|| {
        let read = read_custom(&id);
        files.note(&id, read.read, read.categories.clone());
        read.categories
    });
    let list = JumpList {
        recent: read_recent(&id, RecentKind::Recent, MOST_RECENT),
        frequent: read_recent(&id, RecentKind::Frequent, MOST_RECENT),
        custom,
    };
    JumpOutcome::Read { id, list }
}

impl AppState {
    /// Start the jump lists worker.
    pub(in crate::app::state) fn spawn_jump_lists_worker(&mut self) -> Result<(), Error> {
        let outcomes = outcome_queue();
        let poster = self.host.handle().worker_poster();
        let mut files = KeptFiles::default();
        let worker = RequestWorker::spawn(
            "jump-lists",
            ServeOrder::NewestFirst,
            Arc::clone(&outcomes),
            move || {
                if let Err(error) = poster.post_signal(SystemEvent::WorkResultsReady) {
                    eprintln!("hexway: an app's jump list could not be reported: {error}");
                }
            },
            move |request: JumpRequest, _| serve(request, &mut files),
        )
        .map_err(crate::app::Error::from)?;
        self.workers.jump_lists = Some(JumpLists {
            worker,
            outcomes,
            cache: JumpCache::default(),
            hovered: None,
            menu: None,
            last_run: None,
        });
        Ok(())
    }

    /// The jump list ID of the button `key` on `bar` and where it came from,
    /// when its app is known.
    pub(super) fn slot_jump_list_id(&self, bar: WindowHandle, key: u64) -> Option<(String, IdSource)> {
        let slot = self.slot_on(bar, key)?;
        let entry = slot.windows.first().and_then(|bits| self.windows.model.entry(*bits));
        let pins = self.settings.session.store().pins();
        let pin = slot.pin.and_then(|index| pins.get(index));
        jump_list_id(entry, pin, &self.windows.lookup)
    }

    /// Ask for the list of `id`'s app, unless one was read moments ago.
    pub(super) fn request_jump_list(&mut self, (id, source): (&str, IdSource)) {
        let Some(jump) = &mut self.workers.jump_lists else {
            return;
        };
        if jump.cache.ask(id, Instant::now()) && jump.worker.request(JumpRequest::Read { id: id.to_owned() }) {
            trace_jump_list(|| format!("{id}: asked, the ID from {source:?}"));
        }
    }

    /// Ask for `target` to be taken off the list of `id`'s app, named `app`.
    pub(super) fn request_jump_removal(&mut self, id: String, app: String, target: JumpTarget) {
        if let Some(jump) = &self.workers.jump_lists {
            jump.worker.request(JumpRequest::Remove { id, app, target });
        }
    }

    /// The pointer came onto the button `key` on `bar`, or off every button:
    /// a button newly hovered has its app's list read ahead of its menu.
    pub(in crate::app::state) fn prefetch_jump_list(&mut self, bar: WindowHandle, key: Option<u64>) {
        let hovered = key.map(|key| (bar, key));
        let Some(jump) = &mut self.workers.jump_lists else {
            return;
        };
        if std::mem::replace(&mut jump.hovered, hovered) == hovered {
            return;
        }
        if let Some((id, source)) = key.and_then(|key| self.slot_jump_list_id(bar, key)) {
            self.request_jump_list((&id, source));
        }
    }

    /// Keep each list the worker read, for the next menu that opens; an item
    /// Windows took off its list leaves the kept one, and the chip says so.
    pub(in crate::app::state) fn drain_jump_lists(&mut self) {
        let Some(jump) = &mut self.workers.jump_lists else {
            return;
        };
        let mut removed = Vec::new();
        let outcomes = take_outcomes(&jump.outcomes);
        let changed = !outcomes.is_empty();
        for outcome in outcomes {
            match outcome {
                JumpOutcome::Read { id, list } => jump.cache.store(&id, list),
                JumpOutcome::Removed { id, app, target, taken: true } => {
                    jump.cache.remove_item(&id, &target);
                    removed.push(app);
                }
                JumpOutcome::Removed { taken: false, .. } => {
                    eprintln!("hexway: Windows did not take an item off an app's list");
                }
            }
        }
        removed.into_iter().for_each(|app| self.say_jump_item_removed(app));
        if hands_lists_over(changed, self.start.visible) {
            self.hand_jump_lists_to_start();
        }
    }

    /// Hand Start every list read, as its menus show them: by each app's
    /// ID, the presenting rule applied, with no "New window" of Hexway's to
    /// give way to. Start asked Windows as it opened, so nothing is waited for
    /// a second time.
    pub(in crate::app::state) fn hand_jump_lists_to_start(&mut self) {
        let Some(jump) = &self.workers.jump_lists else {
            return;
        };
        let rules = SectionRules { presenting: presenting_known(), new_window: None };
        let lists = jump
            .cache
            .lists()
            .map(|(id, list)| StartJumpList { id: id.to_owned(), sections: jump_sections(list, rules) })
            .collect();
        self.start.start.set_jump_lists(lists);
    }
}

/// Whether the lists go to Start after a drain: only when the worker
/// answered and Start is shown, since each open of Start hands them over.
fn hands_lists_over(answered: bool, start_shown: bool) -> bool {
    answered && start_shown
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::hands_lists_over;

    #[test]
    fn the_lists_go_to_start_only_when_they_changed_while_it_shows() {
        assert!(hands_lists_over(true, true));
        assert!(!hands_lists_over(true, false), "a hidden Start takes them at its next open");
        assert!(!hands_lists_over(false, true), "nothing new");
    }
}
