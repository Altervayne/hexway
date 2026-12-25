//! What an import says asks before it runs is what then asks.

// -- Crate Imports --
use super::ImportMode;
use super::bundle_hostile_tests::{HEAD, applied, import_with};
use crate::config::{TileTarget, store_from_text, untrusted_records};

#[test]
fn a_run_asks_when_its_whole_command_or_routine_does() {
    let text = format!(
        "{HEAD}[command.a]\nkind = action\naction = terminal_admin\n\
         [command.b]\nkind = action\naction = terminal_admin\nask_first = true\n\
         [command.c]\nkind = action\naction = restart\n[command.d]\nkind = open\ntarget = url:https://a.example\n\
         [command.e]\nkind = open\ntarget = app:Mail.App\n\
         [routine.r]\nname = R\n[routine_step.r.s]\norder = 1\nkind = action\naction = lock\n"
    );
    let store = store_from_text("");
    let plan = import_with(&store, &text, &[], ImportMode::AddPages);
    assert_eq!(plan.runs.iter().map(|run| run.asks).collect::<Vec<_>>(), [false, true, true, true, false, true]);
    let after = applied(&store, &plan);
    for (command, run) in after.start().commands().iter().zip(&plan.runs) {
        let target = TileTarget::Command(command.id.clone());
        let untrusted = untrusted_records(after.start(), &target, None, &|_, _| false);
        assert_eq!(!untrusted.is_empty() || after.start().asks_anyway(&target), run.asks, "{:?}", run.run);
    }
}
