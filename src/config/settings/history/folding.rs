//! Folding a later change into a step, and telling a screen record's
//! creation, which no step holds.

// -- Crate Imports --
use super::super::operation::Change;
use crate::config::records::{RecordClass, record_class_of};

/// Whether a change creates a screen record.
pub(super) fn creates_screen_record(change: &Change) -> bool {
    matches!(
        change,
        Change::Record {
            before: None,
            after: Some(_),
            ..
        }
    ) && record_class_of(change.section()) == Some(RecordClass::Screen)
}

/// Fold one change into a step's: a later change to a key the step changed
/// keeps the step's value before and takes the later value after.
pub(super) fn fold_change(changes: &mut Vec<Change>, change: Change) {
    if let Change::Key {
        section,
        key,
        after,
        ..
    } = &change
    {
        let earlier = changes.iter_mut().find(|earlier| {
            matches!(earlier, Change::Key { section: earlier_section, key: earlier_key, .. }
                if earlier_section.eq_ignore_ascii_case(section) && earlier_key.eq_ignore_ascii_case(key))
        });
        if let Some(Change::Key {
            after: earlier_after,
            ..
        }) = earlier
        {
            *earlier_after = after.clone();
            return;
        }
    }
    changes.push(change);
}
