//! What a run needs trusted before it may start without asking: an `open` or
//! `run` command, every routine together with each such command its steps
//! name, and a path or URL tile. An installed app, a search, Hexway's own
//! actions and a `config.ini` launcher never ask. Trust is checked against
//! the fingerprint of what the record runs now, so an edit since it was
//! trusted makes it ask again.

// -- Crate Imports --
use super::StartRecords;
use super::runnable::{Runnable, StepRun};
use super::target::TileTarget;
use crate::config::trust::{fingerprint_of, ran_fingerprint, resolved_open_text};

/// The records running `target` needs trusted that `trusted` does not yet
/// trust at their current fingerprint, each with that fingerprint: what the
/// ask lists. `tile` names the tile record the run comes from, if any.
pub fn untrusted_records(
    records: &StartRecords,
    target: &TileTarget,
    tile: Option<&str>,
    trusted: &dyn Fn(&str, &str) -> bool,
) -> Vec<(String, String)> {
    untrusted_running(records, target, tile, &[], trusted)
}

/// `untrusted_records`, a routine's steps in `rematched`, by their place in
/// the run, running another app entry than they store: the routine is
/// fingerprinted on what they run instead, so a re-match asks again.
pub fn untrusted_running(
    records: &StartRecords,
    target: &TileTarget,
    tile: Option<&str>,
    rematched: &[(usize, &Runnable)],
    trusted: &dyn Fn(&str, &str) -> bool,
) -> Vec<(String, String)> {
    let mut needed: Vec<(String, String)> = Vec::new();
    let need_command = |id: &str, needed: &mut Vec<(String, String)>| {
        if let Some(command) = records.commands.iter().find(|command| command.id == id) {
            let record = format!("command.{id}");
            if command.run.needs_trust() && !needed.iter().any(|(name, _)| *name == record) {
                needed.push((record, command.fingerprint.clone()));
            }
        }
    };
    match target {
        TileTarget::Command(id) => need_command(id, &mut needed),
        TileTarget::Routine(id) => {
            if let Some(routine) = records.routines.iter().find(|routine| routine.id == *id) {
                let fingerprint = ran_fingerprint(&routine.fingerprint, rematched);
                needed.push((format!("routine.{id}"), fingerprint));
                for step in &routine.steps {
                    if let StepRun::Command(command) = &step.run {
                        need_command(command, &mut needed);
                    }
                }
            }
        }
        TileTarget::Path(_) | TileTarget::Url(_) => {
            if let Some(record) = tile {
                needed.extend(untrusted_tile(records, record, target, &|_, _| false));
            }
        }
        TileTarget::App(_) | TileTarget::Builtin(_) | TileTarget::Launcher(_) => {}
    }
    needed.retain(|(record, fingerprint)| !trusted(record, fingerprint));
    needed
}

/// What activating the tile `record` needs trusted when it runs `running`
/// (its own target, or the program an app tile falls back to), if
/// `trusted` does not trust it yet: the tile itself, fingerprinted on the
/// target it would actually run. Only a path or URL needs trust. A record the
/// file no longer holds comes back with an empty fingerprint, which nothing
/// can trust.
pub fn untrusted_tile(
    records: &StartRecords,
    record: &str,
    running: &TileTarget,
    trusted: &dyn Fn(&str, &str) -> bool,
) -> Option<(String, String)> {
    if !matches!(running, TileTarget::Path(_) | TileTarget::Url(_)) {
        return None;
    }
    let tile = record
        .strip_prefix("tile.")
        .and_then(|id| records.tiles.iter().find(|tile| tile.id == id));
    let Some(tile) = tile else {
        return Some((record.to_owned(), String::new()));
    };
    let fingerprint = fingerprint_of(&[tile.canonical.clone(), resolved_open_text(running)]);
    (!trusted(record, &fingerprint)).then(|| (record.to_owned(), fingerprint))
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::{untrusted_records, untrusted_tile};
    use crate::config::start::TileTarget;
    use crate::config::store_from_text;

    const FILE: &str = "[command.build]\nkind = run\nprogram = cargo\nargument.1 = build\n\n\
                        [command.find]\nkind = search\nquery = rust\n\n\
                        [routine.work]\nname = Work\n\n\
                        [routine_step.work.a]\norder = 2\nkind = command\n\
                        target = command.build\n\n\
                        [routine_step.work.b]\norder = 1\nkind = wait\nmilliseconds = 500\n\n\
                        [page.p]\n\n[tile.t]\nparent = page.p\ntarget = path:C:\\Tools\n";

    fn untrusted(text: &str, target: TileTarget, tile: Option<&str>) -> Vec<String> {
        let store = store_from_text(text);
        untrusted_records(store.start(), &target, tile, &|_, _| false)
            .into_iter()
            .map(|(record, _)| record)
            .collect()
    }

    #[test]
    fn a_routine_asks_with_every_command_its_steps_run() {
        assert_eq!(
            untrusted(FILE, TileTarget::Routine("work".to_owned()), None),
            ["routine.work", "command.build"]
        );
        assert_eq!(
            untrusted(FILE, TileTarget::Command("build".to_owned()), None),
            ["command.build"]
        );
        assert!(untrusted(FILE, TileTarget::Command("find".to_owned()), None).is_empty());
        assert_eq!(
            untrusted(
                FILE,
                TileTarget::Path("C:\\Tools".to_owned()),
                Some("tile.t")
            ),
            ["tile.t"]
        );
        assert!(untrusted(FILE, TileTarget::App("Pkg!App".to_owned()), None).is_empty());
    }

    #[test]
    fn steps_run_in_their_order_and_reordering_asks_again() {
        let store = store_from_text(FILE);
        let routine = &store.start().routines()[0];
        assert_eq!(
            routine
                .steps
                .iter()
                .map(|step| step.id.as_str())
                .collect::<Vec<_>>(),
            ["b", "a"]
        );
        let renumbered = FILE
            .replace("order = 2\nkind = command", "order = 20\nkind = command")
            .replace("order = 1\nkind = wait", "order = 10\nkind = wait");
        let reordered = FILE
            .replace("order = 2\nkind = command", "order = 1\nkind = command")
            .replace("order = 1\nkind = wait", "order = 2\nkind = wait");
        let fingerprint = |text: &str| {
            store_from_text(text).start().routines()[0]
                .fingerprint
                .clone()
        };
        assert_eq!(fingerprint(&renumbered), routine.fingerprint);
        assert_ne!(fingerprint(&reordered), routine.fingerprint);
    }

    #[test]
    fn trust_written_into_a_copied_settings_file_trusts_nothing() {
        let store = store_from_text(FILE);
        let fingerprint = store.start().routines()[0].fingerprint.clone();
        let forged = format!("{FILE}\n[trust]\nroutine.work = {fingerprint}\n");
        assert_eq!(
            untrusted(&forged, TileTarget::Routine("work".to_owned()), None),
            ["routine.work", "command.build"]
        );
    }

    #[test]
    fn an_edited_command_asks_again_under_the_same_name() {
        let store = store_from_text(FILE);
        let trusted: Vec<(String, String)> = untrusted_records(
            store.start(),
            &TileTarget::Routine("work".to_owned()),
            None,
            &|_, _| false,
        );
        let is_trusted = |record: &str, fingerprint: &str| {
            trusted
                .iter()
                .any(|(name, value)| name == record && value == fingerprint)
        };
        assert!(
            untrusted_records(
                store.start(),
                &TileTarget::Routine("work".to_owned()),
                None,
                &is_trusted
            )
            .is_empty()
        );
        let edited = store_from_text(&FILE.replace("argument.1 = build", "argument.1 = publish"));
        assert_eq!(
            untrusted_records(
                edited.start(),
                &TileTarget::Routine("work".to_owned()),
                None,
                &is_trusted
            )
            .into_iter()
            .map(|(record, _)| record)
            .collect::<Vec<_>>(),
            ["command.build"]
        );
    }

    const BACKUP: &str = "[routine.r]\nname = Backup\n\n[routine_step.r.s]\nkind = open\n\
                          target = app:Contoso.Terminal_0000000000000!App\nargument.1 = robocopy\n\
                          argument.2 = C:/Data\nargument.3 = /MIR\n";

    #[test]
    fn argument_numbers_that_alias_or_start_at_zero_are_refused() {
        assert!(store_from_text(BACKUP).start().routines()[0].usable);
        let aliased = BACKUP.replace(
            "argument.3 = /MIR",
            "argument.02 = D:/Backup\nargument.3 = /MIR",
        );
        let zero = BACKUP.replace("argument.1 = robocopy", "argument.0 = robocopy");
        for text in [aliased, zero] {
            assert!(
                !store_from_text(&text).start().routines()[0].usable,
                "{text}"
            );
        }
        let command = "[command.c]\nkind = run\nprogram = cargo\nargument.1 = build\n";
        assert_eq!(store_from_text(command).start().commands().len(), 1);
        let aliased = command.replace(
            "argument.1 = build",
            "argument.1 = build\nargument.01 = publish",
        );
        assert!(store_from_text(&aliased).start().commands().is_empty());
    }

    #[test]
    fn a_routine_fingerprint_is_pinned_and_covers_the_arguments_in_their_order() {
        // A change to the canonical text, the resolved text or the hash breaks
        // this, and with it every routine trust.ini already holds.
        let fingerprint = |text: &str| {
            store_from_text(text).start().routines()[0]
                .fingerprint
                .clone()
        };
        assert_eq!(
            fingerprint(BACKUP),
            "877744389ab90c9d2bf57a863b4e5379fbca320b94b0d0f013f0fbd7625887de"
        );
        let swapped = BACKUP
            .replace("argument.2 = C:/Data", "argument.2 = /MIR")
            .replace("argument.3 = /MIR", "argument.3 = C:/Data");
        assert_ne!(fingerprint(&swapped), fingerprint(BACKUP));
    }

    #[test]
    fn a_command_and_a_tile_fingerprint_are_pinned_through_the_reader() {
        // As with the routine pin: a change here revokes every trust.ini entry
        // already written.
        let command = "[command.c3]\nname = Clean build\nkind = run\nprogram = cargo\n\
                       argument.1 = build\nfolder = %USERPROFILE%\\Dev\n";
        assert_eq!(
            store_from_text(command).start().commands()[0].fingerprint,
            "4383714e802bac4d046566e45d1a833419793102784a6b6aa1a67f0fa9456eb6"
        );
        let store = store_from_text(FILE);
        let tools = TileTarget::Path("C:\\Tools".to_owned());
        let tile = untrusted_tile(store.start(), "tile.t", &tools, &|_, _| false);
        assert_eq!(
            tile.map(|(_, fingerprint)| fingerprint).as_deref(),
            Some("3f66137e6c99b0f7ee777f16ab5a972c543e99017015a618b1f95ef3bbba01da")
        );
    }
}
