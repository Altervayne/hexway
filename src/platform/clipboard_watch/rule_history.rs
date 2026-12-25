//! The rules replaced while a copy was still to be looked at. The watch looks
//! some time after a copy is made, longer on a busy PC, and the rules can be
//! relaxed in between: a copy made during a pause would then be judged by the
//! rules that follow it. Each set replaced is kept with the clipboard's
//! sequence number at that moment, and has its say on every copy that may be
//! older than it, until the watch has looked past it.

// -- Std Imports --
use std::sync::Arc;

// -- Crate Imports --
use super::Shared;
use super::owner::Origin;
use super::rules::{ReadSet, WatchRules, decide};

#[derive(Default)]
pub(super) struct RuleHistory {
    /// The number of the last copy the watch is done with.
    looked: u32,
    /// Rules and the clipboard's number as they were replaced, oldest first.
    replaced: Vec<(u32, Arc<WatchRules>)>,
}

/// Whether the clipboard had number `sequence` later than it had `other`. The
/// numbers wrap.
fn is_after(sequence: u32, other: u32) -> bool {
    (sequence.wrapping_sub(other) as i32) > 0
}

impl Shared {
    /// Put `rules` in force. `sequence` reads the clipboard's number once they
    /// are, so a copy made just then answers to both sets.
    pub(super) fn replace_rules(&self, rules: &Arc<WatchRules>, sequence: &dyn Fn() -> u32) {
        let Ok(mut held) = self.rules.write() else {
            return;
        };
        let replaced = std::mem::replace(&mut *held, Arc::clone(rules));
        // Still under the rules' lock: whoever reads the new rules finds the
        // old ones here.
        if let Ok(mut history) = self.history.lock() {
            let sequence = sequence();
            if sequence != history.looked {
                history.replaced.push((sequence, replaced));
            }
        }
    }

    /// The watch is done with the copy numbered `sequence`.
    pub(super) fn looked_at(&self, sequence: u32) {
        if let Ok(mut history) = self.history.lock() {
            history.looked = sequence;
            history.replaced.retain(|(replaced, _)| is_after(*replaced, sequence));
        }
    }

    /// The number of the last copy the watch is done with.
    #[cfg(test)]
    pub(super) fn looked(&self) -> u32 {
        self.history.lock().unwrap().looked
    }

    /// Whether rules were replaced while the clipboard had a number after
    /// `sequence`.
    pub(super) fn has_replaced_since(&self, sequence: u32) -> bool {
        self.history.lock().is_ok_and(|history| history.replaced.iter().any(|(replaced, _)| is_after(*replaced, sequence)))
    }

    /// What may be read of a copy from `origin`, made at any number after
    /// `sequence`: what the rules in force and every set replaced since then
    /// all allow.
    pub(super) fn allowed(&self, sequence: u32, origin: &Origin) -> Option<ReadSet> {
        let set = decide(&*self.rules()?, false, origin)?;
        let history = self.history.lock().ok()?;
        let mut since = history.replaced.iter().filter(|(replaced, _)| is_after(*replaced, sequence));
        since.try_fold(set, |set, (_, rules)| Some(set.and(decide(rules, false, origin)?)))
    }
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::{Origin, ReadSet, Shared, WatchRules};
    use crate::platform::clipboard_watch::loop_script::keeping_all;
    use std::sync::Arc;

    #[test]
    fn rules_replaced_have_their_say_on_older_copies_alone_until_the_watch_is_past_them() {
        for start in [10, u32::MAX - 1] {
            let shared = Shared::with_rules(keeping_all());
            let replace = |rules, moved: u32| shared.replace_rules(&Arc::new(rules), &|| start.wrapping_add(moved));
            let allowed = |moved: u32| shared.allowed(start.wrapping_add(moved), &Origin::default());
            shared.looked_at(start);
            replace(WatchRules { paused: true, ..keeping_all() }, 0);
            assert!(!shared.has_replaced_since(start), "nothing was copied under them");
            replace(WatchRules { keep_rich: false, ..keeping_all() }, 5);
            replace(keeping_all(), 8);
            assert_eq!(allowed(4), None, "made during the pause");
            assert_eq!(allowed(5), Some(ReadSet { rich: false, images: true, files: true }));
            assert_eq!(allowed(8), Some(ReadSet { rich: true, images: true, files: true }));
            assert!(shared.has_replaced_since(start) && !shared.has_replaced_since(start.wrapping_add(8)));
            shared.looked_at(start.wrapping_add(5));
            assert_eq!(allowed(0), Some(ReadSet { rich: false, images: true, files: true }));
            shared.looked_at(start.wrapping_add(8));
            assert!(shared.history.lock().unwrap().replaced.is_empty());
        }
    }
}
