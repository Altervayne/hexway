//! An imported item that opens a terminal as administrator asks before it first
//! runs, itself or through a command; the person's own never does, and a command
//! marked "Ask first" keeps its own ask.

// -- Crate Imports --
use super::run::{Picked, RingRun};
use super::run_tests::{pick, ring_of};
use crate::app::state::run_ask_rules::untrusted_of;
use crate::config::{TileTarget, store_from_text};
use crate::ui::{QuickAction, StartRun};

#[test]
fn an_imported_item_opening_a_terminal_as_administrator_asks_once_and_the_person_s_own_never() {
    let own = ring_of("builtin:terminal_admin");
    let admin = store_from_text(&own);
    let quick = Picked::Run(RingRun::Start(StartRun::Quick(QuickAction::TerminalAdmin)));
    assert_eq!(pick(&admin, &admin, 0, &[]), quick);
    let imported = store_from_text(&format!("{own}origin = import\n"));
    let Picked::Run(RingRun::Start(run)) = pick(&imported, &imported, 0, &[]) else {
        panic!("a run");
    };
    let asked = untrusted_of(&imported, &run, &|_, _| false);
    assert_eq!(asked.iter().map(|(record, _)| record.as_str()).collect::<Vec<_>>(), ["ring_item.a"]);
    let trusts = |record: &str, print: &str| asked.iter().any(|held| (held.0.as_str(), held.1.as_str()) == (record, print));
    assert!(untrusted_of(&imported, &run, &trusts).is_empty(), "only once");
    // Its other actions run at once, imported or not.
    let lock = store_from_text(&format!("{}origin = import\n", ring_of("builtin:lock")));
    assert_eq!(pick(&lock, &lock, 0, &[]), Picked::Run(RingRun::Start(StartRun::Quick(QuickAction::Lock))));
}

#[test]
fn an_imported_item_reaching_that_terminal_through_a_command_asks_the_same_way() {
    let command = "[command.c9]\nname = Notepad\nkind = action\naction = terminal_admin\norigin = import\n";
    let own = store_from_text(&format!("{command}{}", ring_of("command.c9")));
    let record = Picked::Run(RingRun::Record(TileTarget::Command("c9".to_owned())));
    assert_eq!(pick(&own, &own, 0, &[]), record, "the person's own item");
    let imported = store_from_text(&format!("{command}{}origin = import\n", ring_of("command.c9")));
    let Picked::Run(RingRun::Start(run)) = pick(&imported, &imported, 0, &[]) else {
        panic!("a run");
    };
    assert!(matches!(&run, StartRun::OpenElevated { target: TileTarget::Builtin(token), .. } if token == "terminal_admin"));
    let asked = untrusted_of(&imported, &run, &|_, _| false);
    assert_eq!(asked.len(), 1);
    let trusts = |record: &str, print: &str| (record, print) == (asked[0].0.as_str(), asked[0].1.as_str());
    assert!(untrusted_of(&imported, &run, &trusts).is_empty(), "only once");
}

#[test]
fn a_command_marked_ask_first_keeps_its_own_ask_whoever_chose_the_item() {
    let command = "[command.c9]\nname = Notepad\nkind = action\naction = terminal_admin\nask_first = true\norigin = import\n";
    let store = store_from_text(&format!("{command}{}origin = import\n", ring_of("command.c9")));
    let target = TileTarget::Command("c9".to_owned());
    assert!(store.start().asks_anyway(&target), "every time");
    assert_eq!(pick(&store, &store, 0, &[]), Picked::Run(RingRun::Record(target)));
}
