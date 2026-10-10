//! The editors' promise: a change never leaves a usable routine or quick
//! command unable to run. A record the change removes outright is the
//! person's choice; one it keeps must still be usable afterwards, or the
//! whole change is refused and the file keeps its last good values.

// -- Crate Imports --
use crate::config::settings::{SettingsStore, StoreOperation};

/// The first record `operations` would leave unusable, by section, if any.
pub(super) fn breaks_a_record(
    store: &SettingsStore,
    operations: &[StoreOperation],
) -> Option<String> {
    let Ok((after, _)) = store.with_operations(operations) else {
        return None;
    };
    let before = store.start();
    let kept = |section: &str| {
        after
            .start()
            .span_names()
            .iter()
            .any(|name| name.eq_ignore_ascii_case(section))
    };
    for command in before.commands() {
        let section = format!("command.{}", command.id);
        let usable_after = after
            .start()
            .commands()
            .iter()
            .any(|later| later.id == command.id);
        if kept(&section) && !usable_after {
            return Some(section);
        }
    }
    for routine in before.routines().iter().filter(|routine| routine.usable) {
        let section = format!("routine.{}", routine.id);
        let usable_after = after
            .start()
            .routines()
            .iter()
            .any(|later| later.id == routine.id && later.usable);
        if kept(&section) && !usable_after {
            return Some(section);
        }
    }
    None
}
