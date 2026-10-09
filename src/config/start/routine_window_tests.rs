//! Routine steps' window keys through the reader: placement keys stay
//! cosmetic for trust while matchers, `member` and a hive step do not; a hive
//! step naming a hive the file does not hold makes its routine not used; a
//! dangling `member` or `finish_on` is reported and ignored; a dropped
//! matcher leaves the step waiting for no window.

#[cfg(test)]
mod tests {
    use crate::config::diagnostic::{Diagnostic, FilePolicy, report_lines};
    use crate::config::settings::SettingsStore;
    use crate::config::{RoutineRecord, RunWindow, Runnable, ScreenChoice, StepRun};

    fn notepad() -> Runnable {
        Runnable::Run {
            program: "notepad.exe".to_owned(),
            arguments: Vec::new(),
            folder: None,
            window: RunWindow::Normal,
            elevated: false,
        }
    }

    const ROUTINE: &str = "[routine.work]\nname = Work\n\
                           [routine_step.work.a]\norder = 1\nkind = run\nprogram = notepad.exe\n\
                           [routine_step.work.b]\norder = 2\nkind = open\ntarget = path:C:\\Tools\\x.exe\n";

    fn read(text: &str) -> (RoutineRecord, Vec<String>) {
        let mut diagnostics: Vec<Diagnostic> = Vec::new();
        let store =
            SettingsStore::from_bytes(Some(text.as_bytes()), &mut diagnostics).expect("decodes");
        let lines = report_lines("settings.ini", FilePolicy::SettingsFile, diagnostics);
        (store.start().routines()[0].clone(), lines)
    }

    fn with_step_keys(keys: &str) -> String {
        ROUTINE.replace(
            "program = notepad.exe\n",
            &format!("program = notepad.exe\n{keys}"),
        )
    }

    #[test]
    fn placement_keys_never_change_what_trust_was_given_and_matchers_do() {
        let (base, _) = read(ROUTINE);
        let placed = with_step_keys("screen = left\nzone = right_half\nstate = maximized\n");
        let (moved, lines) = read(&placed);
        assert!(lines.is_empty(), "{lines:?}");
        assert_eq!(moved.fingerprint, base.fingerprint);
        let finish = ROUTINE.replace("name = Work\n", "name = Work\nfinish_on = b\n");
        assert_eq!(read(&finish).0.fingerprint, base.fingerprint);
        for keys in [
            "match_process = notepad.exe\n",
            "if_open = skip\n",
            "wait = none\n",
        ] {
            assert_ne!(
                read(&with_step_keys(keys)).0.fingerprint,
                base.fingerprint,
                "{keys}"
            );
        }
    }

    #[test]
    fn a_hive_step_needs_its_hive_in_the_file() {
        let hive_step = "[routine_step.work.c]\norder = 3\nkind = hive\ntarget = hive.writing\n";
        let dangling = format!("{ROUTINE}{hive_step}");
        let (routine, lines) = read(&dangling);
        assert!(!routine.usable);
        assert!(
            lines.iter().any(|line| line.contains("hive.writing")),
            "{lines:?}"
        );
        let held = format!("{dangling}[hive.writing]\nname = Writing\n");
        let (routine, _) = read(&held);
        assert!(routine.usable);
        assert_eq!(routine.steps[2].run, StepRun::Hive("writing".to_owned()));
        let (base, _) = read(ROUTINE);
        assert_ne!(routine.fingerprint, base.fingerprint);
    }

    #[test]
    fn a_dangling_member_or_finish_on_is_reported_and_ignored() {
        let text = with_step_keys("member = hive_member.writing.notes\n")
            .replace("name = Work\n", "name = Work\nfinish_on = gone\n");
        let (routine, lines) = read(&text);
        assert!(routine.usable);
        assert_eq!(routine.steps[0].member, None);
        assert_eq!(routine.finish_on, None);
        assert_eq!(lines.len(), 2, "{lines:?}");
        let held = format!(
            "{}[hive.writing]\n[hive_member.writing.notes]\n",
            with_step_keys("member = hive_member.Writing.Notes\n")
        );
        let (routine, _) = read(&held);
        assert_eq!(
            routine.steps[0].member.as_deref(),
            Some("hive_member.writing.notes")
        );
    }

    #[test]
    fn a_dropped_matcher_leaves_a_step_that_waits_for_no_window() {
        let (routine, lines) = read(&with_step_keys(
            "match_process = C:\\notepad.exe\nzone = left_half\n",
        ));
        assert!(routine.usable, "placement never stops a routine");
        assert_eq!(lines.len(), 1, "{lines:?}");
        let run = notepad();
        assert!(routine.steps[0].window.window(Some(&run)).is_none());
        let (routine, _) = read(&with_step_keys("zone = left_half\nscreen = right\n"));
        let window = routine.steps[0].window.window(Some(&run)).expect("waits");
        let place = window.place.expect("placed");
        assert_eq!(
            place.screen,
            ScreenChoice::Toward(crate::config::Direction::Right)
        );
    }

    #[test]
    fn a_hive_step_drops_its_member_and_a_malformed_member_is_refused() {
        let text = format!(
            "{ROUTINE}[routine_step.work.c]\norder = 3\nkind = hive\ntarget = hive.w\n\
             member = hive_member.w.notes\n[hive.w]\n[hive_member.w.notes]\n\
             match_process = notepad.exe\n"
        );
        let (routine, lines) = read(&text);
        assert_eq!(routine.steps[2].member, None);
        assert_eq!(lines.len(), 1, "{lines:?}");
        let (routine, lines) = read(&with_step_keys("member = hive.w\n"));
        assert_eq!(routine.steps[0].member, None);
        assert_eq!(lines.len(), 1, "{lines:?}");
    }

    #[test]
    fn a_hive_step_is_fingerprinted_on_the_hive_it_brings_forward() {
        use crate::config::trust::resolved_step_text;
        assert_eq!(
            resolved_step_text(&StepRun::Hive("w".to_owned())),
            "[runs]\nhive=w\n"
        );
    }
}
