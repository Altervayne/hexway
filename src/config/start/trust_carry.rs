//! Trust across the person's own edits: when a change made in Hexway alters
//! what a trusted record runs, the record stays trusted at its new
//! fingerprint. Only a record trusted just before the change carries; one
//! that was not stays untrusted, so an edit never starts trust. Each command
//! carries on its own, apart from the routines that run it. Reloads from
//! disk, imports and restores never come here.

// -- Crate Imports --
use super::StartRecords;
use super::runnable::StepRun;
use super::target::TileTarget;
use crate::config::trust::{fingerprint_of, resolved_open_text};

/// Every record whose trust is checked, with the fingerprint it would be
/// trusted at: the commands that open or run something, the routines, and
/// the path and link tiles.
pub fn trust_fingerprints(records: &StartRecords) -> Vec<(String, String)> {
    let commands = records
        .commands
        .iter()
        .filter(|command| command.run.needs_trust())
        .map(|command| {
            (
                format!("command.{}", command.id),
                command.fingerprint.clone(),
            )
        });
    let routines = records
        .routines
        .iter()
        .filter(|routine| routine.usable)
        .map(|routine| {
            (
                format!("routine.{}", routine.id),
                routine.fingerprint.clone(),
            )
        });
    let tiles = records.tiles.iter().filter_map(|tile| {
        let target = tile.target.as_ref()?;
        if !matches!(target, TileTarget::Path(_) | TileTarget::Url(_)) {
            return None;
        }
        let fingerprint = fingerprint_of(&[tile.canonical.clone(), resolved_open_text(target)]);
        Some((format!("tile.{}", tile.id), fingerprint))
    });
    commands.chain(routines).chain(tiles).collect()
}

/// The records a change from `before` to `after` keeps trusted at their new
/// fingerprints: each whose fingerprint changed and whom `trusted` trusted
/// at its fingerprint in `before`.
pub fn carried_trust(
    before: &StartRecords,
    after: &StartRecords,
    trusted: &dyn Fn(&str, &str) -> bool,
) -> Vec<(String, String)> {
    let earlier = trust_fingerprints(before);
    trust_fingerprints(after)
        .into_iter()
        .filter(|(record, fingerprint)| {
            earlier.iter().any(|(held, previous)| {
                held == record && previous != fingerprint && trusted(held, previous)
            })
        })
        .collect()
}

/// A record's section and the fingerprint its trust is checked at.
pub type TrustEntry = (String, String);

/// The trust "Make it a routine" carries from command `command` to the
/// routine `routine` it became: the command's section and fingerprint before,
/// whose trust decides (`None` for a command that needed no trust, so never
/// asked: the routine then asks no more than it did), and the routine's
/// section and fingerprint after. Only a routine of one step running exactly
/// what the command ran, and asking exactly as it asked, takes the
/// command's verdict. A routine that cannot run holds no steps, so never
/// takes one.
pub fn made_routine_trust(
    before: &StartRecords,
    after: &StartRecords,
    command: &str,
    routine: &str,
) -> Option<(Option<TrustEntry>, TrustEntry)> {
    let command_id = command.strip_prefix("command.")?;
    let routine_id = routine.strip_prefix("routine.")?;
    let command = before.commands.iter().find(|held| held.id == command_id)?;
    let routine = after
        .routines
        .iter()
        .find(|held| held.id == routine_id && held.usable)?;
    let [step] = routine.steps.as_slice() else {
        return None;
    };
    let same_run = step.run == StepRun::Do(command.run.clone());
    if !same_run || step.ask_first != command.ask_first {
        return None;
    }
    let verdict = command.run.needs_trust().then(|| {
        (
            format!("command.{}", command.id),
            command.fingerprint.clone(),
        )
    });
    Some((
        verdict,
        (
            format!("routine.{}", routine.id),
            routine.fingerprint.clone(),
        ),
    ))
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::{carried_trust, made_routine_trust, trust_fingerprints};
    use crate::config::store_from_text;

    const BEFORE: &str = "\
[command.c1]
kind = run
program = a.exe
[routine.r1]
[routine_step.r1.s1]
order = 1
kind = command
target = command.c1
";

    fn records(text: &str) -> crate::config::StartRecords {
        store_from_text(text).start().clone()
    }

    #[test]
    fn a_trusted_record_carries_to_its_new_fingerprint() {
        let before = records(BEFORE);
        let after = records(&BEFORE.replace("a.exe", "b.exe"));
        let trusted_before = trust_fingerprints(&before);
        let trusts = |record: &str, fingerprint: &str| {
            trusted_before
                .iter()
                .any(|(held, print)| held == record && print == fingerprint)
        };
        let carried = carried_trust(&before, &after, &trusts);
        let names: Vec<&str> = carried.iter().map(|(record, _)| record.as_str()).collect();
        assert_eq!(
            names,
            ["command.c1"],
            "the routine runs it but carries on its own"
        );
        let new_print = trust_fingerprints(&after);
        assert!(new_print.contains(&carried[0]));
    }

    #[test]
    fn an_untrusted_record_never_becomes_trusted_by_an_edit() {
        let before = records(BEFORE);
        let after = records(&BEFORE.replace("a.exe", "b.exe"));
        assert!(carried_trust(&before, &after, &|_, _| false).is_empty());
    }

    const COMMAND: &str = "[command.c1]\nkind = run\nprogram = a.exe\nask_first = true\n";
    const MADE: &str = "[routine.r2]\n[routine_step.r2.s]\norder = 1\nkind = run\nprogram = a.exe\nask_first = true\n";

    #[test]
    fn a_command_made_a_routine_hands_its_verdict_only_when_it_runs_the_same() {
        let before = records(COMMAND);
        let made = made_routine_trust(&before, &records(MADE), "command.c1", "routine.r2");
        let (verdict, (to, print)) = made.expect("the verdict carries");
        let (from, _) = verdict.expect("a command that runs a program needs trust");
        assert_eq!((from.as_str(), to.as_str()), ("command.c1", "routine.r2"));
        assert_eq!(print, records(MADE).routines()[0].fingerprint);
        let quiet = MADE.replace("ask_first = true\n", "");
        let other = MADE.replace("a.exe", "b.exe");
        let longer =
            format!("{MADE}[routine_step.r2.t]\norder = 2\nkind = wait\nmilliseconds = 1\n");
        for after in [quiet, other, longer] {
            let made = made_routine_trust(&before, &records(&after), "command.c1", "routine.r2");
            assert!(made.is_none(), "{after}");
        }
        let mut broken = records(MADE);
        broken.routines[0].usable = false;
        let made = made_routine_trust(&before, &broken, "command.c1", "routine.r2");
        assert!(made.is_none(), "a routine that cannot run takes no verdict");
    }

    #[test]
    fn a_command_that_never_asked_makes_a_routine_that_does_not_either() {
        let before = records("[command.c1]\nkind = action\naction = lock\n");
        let after =
            records("[routine.r2]\n[routine_step.r2.s]\norder = 1\nkind = action\naction = lock\n");
        let (verdict, (to, _)) =
            made_routine_trust(&before, &after, "command.c1", "routine.r2").expect("it carries");
        assert_eq!(verdict, None);
        assert_eq!(to, "routine.r2");
    }

    #[test]
    fn a_routine_hotkey_is_not_part_of_what_it_runs() {
        let plain = "[routine.r]\n[routine_step.r.s]\norder = 1\nkind = run\nprogram = a.exe\n";
        let keyed = plain.replace("[routine.r]\n", "[routine.r]\nhotkey = ctrl+alt+r\n");
        let print = |text: &str| records(text).routines()[0].fingerprint.clone();
        assert_eq!(print(plain), print(&keyed));
        assert_ne!(print(plain), print(&plain.replace("a.exe", "b.exe")));
    }

    #[test]
    fn where_a_record_came_from_is_not_part_of_what_it_runs() {
        let file = "[command.c]\nkind = run\nprogram = a.exe\n[routine.r]\n[routine_step.r.s]\norder = 1\nkind = wait\nmilliseconds = 1\n[page.p]\norder = 1\n[tile.t]\nparent = page.p\ntarget = path:C:\\x\n";
        let marked = file
            .replace("program = a.exe\n", "program = a.exe\norigin = import\n")
            .replace("[routine.r]\n", "[routine.r]\norigin = import\n")
            .replace(
                "target = path:C:\\x\n",
                "target = path:C:\\x\norigin = import\n",
            );
        assert_eq!(
            trust_fingerprints(&records(file)),
            trust_fingerprints(&records(&marked))
        );
    }

    #[test]
    fn a_change_that_keeps_the_fingerprint_carries_nothing() {
        let before = records(BEFORE);
        let after = records(&format!("{BEFORE}name = renamed\n"));
        assert!(carried_trust(&before, &after, &|_, _| true).is_empty());
    }
}
