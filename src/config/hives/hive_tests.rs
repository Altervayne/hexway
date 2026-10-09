//! The hive records at their seams: what reads and what is set aside, the
//! arrangement a click chooses, what a capture writes reading back exactly,
//! and every hive edit walking back through the bar's history with its
//! screen records left alone.
#[cfg(test)]
mod tests {

    use crate::config::diagnostic::Diagnostic;
    use crate::config::hives::capture::{
        CapturedPlace, CapturedWindow, PixelBox, capture_rect, member_lines, rect_text, utc_stamp,
    };
    use crate::config::hives::{
        CaptureContext, HiveMode, NewHive, SeenScreen, add_to_hive, choose_arrangement,
        create_hive, delete_hive, remove_from_hive, save_arrangement, set_hive_look,
    };
    use crate::config::screens::ConnectedScreen;
    use crate::config::settings::{
        History, SettingsStore, Step, StepDirection, StoreOperation, plan_step,
    };
    use crate::config::start::{IdSource, PlacementRect, TitleRule, parse_rect};

    /// Ids 00000001, 00000002 and on.
    struct Counting(u64);

    impl IdSource for Counting {
        fn next_value(&mut self) -> u64 {
            self.0 += 1;
            self.0
        }
    }

    fn read(text: &str) -> (SettingsStore, Vec<Diagnostic>) {
        let mut diagnostics = Vec::new();
        let store =
            SettingsStore::from_bytes(Some(text.as_bytes()), &mut diagnostics).expect("decodes");
        (store, diagnostics)
    }

    fn applied(store: &SettingsStore, operations: &[StoreOperation]) -> SettingsStore {
        store.with_operations(operations).expect("applies").0
    }

    const WRITING: &str = "\
    [screen.s1]\nedid_product = A0B4\nedid_manufacturer = DEL\n\
    [hive.writing]\nname = Writing\nlead = notes\ncolor = plum\nhotkey = ctrl+shift+1\n\
    [hive_member.writing.notes]\norder = 2\nmatch_process = notepad.exe\ntitle_rule = any\n\
    [hive_member.writing.files]\norder = 1\nmatch_process = explorer.exe\n\
    match_explorer_folder = F:\\Dev\\hexway\n\
    [hive_arrangement.writing.a0]\nsetup = screen.s1\nsaved = 2026-10-07T09:12:44Z\n\
    member.notes.screen = screen.s1\nmember.notes.rect = 0, 0, 0.5, 1\nmember.notes.rank = 1\n\
    member.files.screen = screen.s1\nmember.files.rect = 0.5, 0, 0.5, 1\nmember.files.state = maximized\n";

    #[test]
    fn a_hive_reads_with_its_members_in_order_and_its_arrangement() {
        let (store, diagnostics) = read(WRITING);
        assert!(diagnostics.is_empty(), "{diagnostics:?}");
        let hive = &store.hives()[0];
        assert_eq!(hive.name_or(""), "Writing");
        assert_eq!(hive.appearance.color.as_deref(), Some("plum"));
        let members: Vec<&str> = hive
            .members
            .iter()
            .map(|member| member.id.as_str())
            .collect();
        assert_eq!(members, ["files", "notes"]);
        assert_eq!(
            hive.lead_member().map(|member| member.id.as_str()),
            Some("notes")
        );
        assert_eq!(hive.members[0].specificity(), 0, "a folder is precise");
        assert_eq!(hive.members[1].specificity(), 3);
        let arrangement = &hive.arrangements[0];
        assert!(arrangement.usable);
        let files = arrangement.placement_of("files").expect("placed");
        assert!(files.maximized);
        assert_eq!(files.rect, parse_rect("0.5, 0, 0.5, 1").unwrap());
        assert_eq!(
            arrangement
                .placement_of("notes")
                .and_then(|placed| placed.rank),
            Some(1)
        );
        assert!(!hive.reopens(), "no rebuild routine");
        assert_eq!(hive.mode_or(HiveMode::OnTop), HiveMode::OnTop);
    }

    #[test]
    fn a_member_that_names_no_app_or_cannot_be_read_fails_alone() {
        let (store, diagnostics) = read(
            "[hive.h]\nlead = gone\n[hive_member.h.a]\ntitle_rule = any\n\
             [hive_member.h.b]\nmatch_process = C:\\x.exe\n[hive_member.h.c]\nmatch_aumid = Calc!App\n\
             [hive_member.ghost.x]\nmatch_process = a.exe\n[hive_member.ghost.y]\nmatch_process = b.exe\n",
        );
        let hive = &store.hives()[0];
        let usable: Vec<bool> = hive
            .members
            .iter()
            .map(|member| member.is_usable())
            .collect();
        assert_eq!(usable, [false, false, true]);
        assert_eq!(hive.lead, None, "a lead naming no member is dropped");
        assert_eq!(
            hive.lead_member().map(|member| member.id.as_str()),
            Some("c")
        );
        // No app, a path in match_process, the dangling lead, the orphans once.
        assert_eq!(diagnostics.len(), 4, "{diagnostics:?}");
    }

    #[test]
    fn an_arrangement_needs_its_screens_and_a_second_for_the_same_screens_is_set_aside() {
        let (store, diagnostics) = read(
            "[screen.s1]\nedid_product = A0B4\n[hive.h]\n[hive_member.h.m]\nmatch_process = a.exe\n\
             [hive_arrangement.h.one]\nsetup = screen.s1\nmember.m.screen = screen.s1\n\
             member.m.rect = 0, 0, 1, 1\nmember.stranger.rect = 0, 0, 1, 1\n\
             [hive_arrangement.h.two]\nsetup = screen.s1\n\
             [hive_arrangement.h.three]\nsetup = screen.gone\n",
        );
        let usable: Vec<bool> = store.hives()[0]
            .arrangements
            .iter()
            .map(|arrangement| arrangement.usable)
            .collect();
        assert_eq!(usable, [true, false, false]);
        assert_eq!(diagnostics.len(), 3, "{diagnostics:?}");
    }

    #[test]
    fn the_click_uses_the_exact_setup_else_the_one_placing_most_here() {
        let (store, _) = read(
            "[screen.a]\nedid_product = AAAA\n[screen.b]\nedid_product = BBBB\n\
             [hive.h]\n[hive_member.h.m]\nmatch_process = a.exe\n[hive_member.h.n]\nmatch_process = b.exe\n\
             [hive_arrangement.h.both]\nsetup = screen.a, screen.b\n\
             member.m.screen = screen.a\nmember.m.rect = 0, 0, 1, 1\n\
             member.n.screen = screen.b\nmember.n.rect = 0, 0, 1, 1\n\
             [hive_arrangement.h.laptop]\nsetup = screen.a\nsaved = 2026-01-01T00:00:00Z\n\
             member.m.screen = screen.a\nmember.m.rect = 0, 0, 0.5, 1\n",
        );
        let arrangements = &store.hives()[0].arrangements;
        let id = |connected: &[&str]| {
            let connected: Vec<String> = connected.iter().map(|id| (*id).to_owned()).collect();
            choose_arrangement(arrangements, &connected).map(|arrangement| arrangement.id.clone())
        };
        assert_eq!(id(&["b", "a"]).as_deref(), Some("both"));
        assert_eq!(id(&["a"]).as_deref(), Some("laptop"));
        assert_eq!(
            id(&["b"]).as_deref(),
            Some("both"),
            "it places one member here"
        );
        assert_eq!(
            id(&["c"]).as_deref(),
            Some("both"),
            "ties go to the larger setup"
        );
    }

    #[test]
    fn every_captured_frame_writes_a_rect_that_reads_back_as_itself() {
        let work = PixelBox {
            left: -1920,
            top: 0,
            right: 0,
            bottom: 1040,
        };
        let mut seed: u64 = 0x2545_f491_4f6c_dd1d;
        let mut next = |range: i32| {
            seed ^= seed << 13;
            seed ^= seed >> 7;
            seed ^= seed << 17;
            (seed % (range as u64 * 2)) as i32 - range
        };
        for _ in 0..2000 {
            let left = next(2400) - 960;
            let top = next(1300) + 400;
            let frame = PixelBox {
                left,
                top,
                right: left + next(1500).abs() + 1,
                bottom: top + next(900).abs() + 1,
            };
            let rect = capture_rect(frame, work);
            assert_eq!(parse_rect(&rect_text(rect)), Ok(rect), "{frame:?}");
        }
        let halves = [
            capture_rect(
                PixelBox {
                    left: -1920,
                    top: 0,
                    right: -960,
                    bottom: 1040,
                },
                work,
            ),
            capture_rect(
                PixelBox {
                    left: -960,
                    top: 0,
                    right: 0,
                    bottom: 1040,
                },
                work,
            ),
        ];
        assert_eq!(
            halves[0].left + halves[0].width,
            halves[1].left,
            "edges meet"
        );
        assert_eq!(rect_text(halves[1]), "0.5, 0, 0.5, 1");
    }

    #[test]
    fn a_capture_finds_its_window_by_exact_title_only_beside_its_own_kind() {
        let window = |title: &str, folder: Option<&str>| CapturedWindow {
            app_user_model_id: None,
            process_name: "Code.exe".to_owned(),
            explorer_folder: folder.map(str::to_owned),
            title: title.to_owned(),
            app: Some("Microsoft.VisualStudioCode".to_owned()),
            place: CapturedPlace {
                screen: 0,
                rect: PlacementRect {
                    left: 0,
                    top: 0,
                    width: 10000,
                    height: 10000,
                },
                maximized: false,
            },
        };
        let alone = member_lines(&window("hub.rs - hexway", None), 1, true);
        assert!(alone.contains(&"title_rule = any".to_owned()));
        assert!(alone.contains(&"app = app:Microsoft.VisualStudioCode".to_owned()));
        let several = member_lines(&window("hub.rs - hexway", None), 1, false);
        assert!(several.contains(&"title = hub.rs - hexway".to_owned()));
        let long = member_lines(&window(&"x".repeat(300), None), 1, false);
        assert!(long.contains(&"title_rule = starts_with".to_owned()));
        let folder = member_lines(&window("hexway", Some("F:\\Dev\\hexway")), 1, false);
        assert!(folder.contains(&"match_explorer_folder = F:\\Dev\\hexway".to_owned()));
        assert!(folder.contains(&"title_rule = any".to_owned()));
        let text = format!("[hive.h]\n[hive_member.h.m]\n{}\n", several.join("\n"));
        let (store, diagnostics) = read(&text);
        assert!(diagnostics.is_empty(), "{diagnostics:?}");
        let matcher = store.hives()[0].members[0].matcher.clone().expect("usable");
        assert_eq!(
            matcher.title,
            Some(TitleRule::Exactly("hub.rs - hexway".to_owned()))
        );
    }

    #[test]
    fn a_utc_stamp_reads_as_a_calendar_date() {
        assert_eq!(utc_stamp(0), "1970-01-01T00:00:00Z");
        assert_eq!(utc_stamp(951_782_400), "2000-02-29T00:00:00Z");
        assert_eq!(utc_stamp(1_791_365_564), "2026-10-07T09:32:44Z");
    }

    /// A capture of two windows on one new screen.
    fn capture_two(store: &SettingsStore, held: &[String]) -> (String, Vec<StoreOperation>) {
        let place = |left: u16| CapturedPlace {
            screen: 0,
            rect: PlacementRect {
                left,
                top: 0,
                width: 5000,
                height: 10000,
            },
            maximized: false,
        };
        let window = |process: &str, left: u16| CapturedWindow {
            app_user_model_id: None,
            process_name: process.to_owned(),
            explorer_folder: None,
            title: process.to_owned(),
            app: None,
            place: place(left),
        };
        let screens = [SeenScreen {
            record: None,
            clues: ConnectedScreen {
                product: Some("A0B4".to_owned()),
                ..ConnectedScreen::default()
            },
            name: Some("DELL".to_owned()),
        }];
        let mut source = Counting(0);
        create_hive(
            CaptureContext {
                store,
                screens: &screens,
                saved: "2026-10-07T09:12:44Z".to_owned(),
                source: &mut source,
                held_ids: held,
            },
            &NewHive {
                name: "Writing".to_owned(),
                color: Some("slate".to_owned()),
                windows: vec![window("notepad.exe", 0), window("code.exe", 5000)],
                lead: 1,
            },
        )
    }

    #[test]
    fn creating_a_hive_writes_what_it_reads_and_undo_keeps_the_screen_record() {
        let (start, _) = read("[hexway]\nschema = 1\n");
        let (id, operations) = capture_two(&start, &[]);
        let (created, changes) = start.with_operations(&operations).expect("applies");
        let mut diagnostics = Vec::new();
        let reread = SettingsStore::from_bytes(Some(&created.serialise()), &mut diagnostics)
            .expect("decodes");
        assert!(diagnostics.is_empty(), "{diagnostics:?}");
        let hive = &reread.hives()[0];
        assert_eq!(hive.id, id);
        assert_eq!(hive.members.len(), 2);
        assert_eq!(
            hive.lead_member().map(|member| member.id.clone()),
            Some(hive.members[1].id.clone())
        );
        assert_eq!(reread.screens().len(), 1);
        let arrangement = &hive.arrangements[0];
        assert_eq!(arrangement.setup, [reread.screens()[0].id.clone()]);
        assert_eq!(arrangement.placements.len(), 2);

        let mut history = History::new();
        history.record(Step {
            label: "New hive".to_owned(),
            changes,
        });
        let step = history.take_undo().expect("a step");
        let plan = plan_step(&step, &created, StepDirection::Undo);
        let undone = applied(&created, &plan.operations);
        assert!(undone.hives().is_empty());
        assert_eq!(undone.screens().len(), 1, "a screen record is never undone");
        assert!(
            !undone
                .line_texts()
                .iter()
                .any(|line| line.starts_with("[hive"))
        );
    }

    #[test]
    fn adding_saving_and_removing_members_write_this_setups_arrangement() {
        let (start, _) = read("[hexway]\nschema = 1\n");
        let (_, operations) = capture_two(&start, &[]);
        let created = applied(&start, &operations);
        let screen = created.screens()[0].id.clone();
        let screens = [SeenScreen {
            record: Some(screen),
            clues: ConnectedScreen::default(),
            name: None,
        }];
        let hive = created.hives()[0].clone();
        let mut source = Counting(100);
        let window = CapturedWindow {
            app_user_model_id: Some("Calc!App".to_owned()),
            process_name: "CalculatorApp.exe".to_owned(),
            explorer_folder: None,
            title: "Calculator".to_owned(),
            app: None,
            place: CapturedPlace {
                screen: 0,
                rect: PlacementRect {
                    left: 2500,
                    top: 2500,
                    width: 5000,
                    height: 5000,
                },
                maximized: true,
            },
        };
        fn context<'context>(
            store: &'context SettingsStore,
            screens: &'context [SeenScreen],
            source: &'context mut Counting,
        ) -> CaptureContext<'context> {
            CaptureContext {
                store,
                screens,
                saved: "2026-10-08T00:00:00Z".to_owned(),
                source,
                held_ids: &[],
            }
        }
        let added = applied(
            &created,
            &add_to_hive(context(&created, &screens, &mut source), &hive, &window)
                .expect("its arrangement can be read"),
        );
        let grown = &added.hives()[0];
        assert_eq!(grown.members.len(), 3);
        assert_eq!(grown.arrangements.len(), 1, "the same setup's arrangement");
        let newcomer = &grown.members[2].id;
        assert!(
            grown.arrangements[0]
                .placement_of(newcomer)
                .is_some_and(|placed| placed.maximized)
        );

        let moved = CapturedPlace {
            screen: 0,
            rect: PlacementRect {
                left: 0,
                top: 0,
                width: 10000,
                height: 10000,
            },
            maximized: false,
        };
        let first = hive.members[0].id.clone();
        let saved = applied(
            &created,
            &save_arrangement(
                context(&created, &screens, &mut source),
                &hive,
                &[(first.clone(), moved, 2)],
            )
            .expect("its arrangement can be read"),
        );
        let placed = saved.hives()[0].arrangements[0]
            .placement_of(&first)
            .cloned()
            .expect("placed");
        assert_eq!(placed.rect.width, 10000);
        assert_eq!(placed.rank, Some(2));

        let lead = hive.lead.clone().expect("a lead");
        let removed = applied(&created, &remove_from_hive(&hive, &lead));
        let left = &removed.hives()[0];
        assert_eq!(left.members.len(), 1);
        assert_eq!(left.lead, None);
        assert!(left.arrangements[0].placement_of(&lead).is_none());
        assert!(
            !removed
                .line_texts()
                .iter()
                .any(|line| line.contains(&format!("member.{lead}.")))
        );
    }

    #[test]
    fn a_hive_takes_its_name_colour_and_mode_and_deletes_with_every_child() {
        let (store, _) = read(&format!(
            "{WRITING}[hive_member.writing.broken]\nnot a line\n"
        ));
        let hive = store.hives()[0].clone();
        let named = applied(
            &store,
            &set_hive_look(&hive, " Review ", None, Some(HiveMode::OnTop)),
        );
        let renamed = &named.hives()[0];
        assert_eq!(renamed.name_or(""), "Review");
        assert_eq!(renamed.appearance.color, None);
        assert_eq!(renamed.mode, Some(HiveMode::OnTop));
        let gone = applied(
            &store,
            &delete_hive(&store, "writing").expect("not used by a routine"),
        );
        assert!(gone.hives().is_empty());
        assert!(
            !gone
                .line_texts()
                .iter()
                .any(|line| line.contains("writing")),
            "faulted children go too"
        );
        assert_eq!(gone.screens().len(), 1);
    }

    #[test]
    fn a_hive_a_routine_brings_forward_cannot_be_deleted() {
        let (store, _) = read(&format!(
            "{WRITING}[routine.r]\nname = Start work\n[routine_step.r.a]\nkind = hive\ntarget = hive.writing\n"
        ));
        let refusal = delete_hive(&store, "writing").expect_err("in use");
        assert_eq!(refusal.0, "Start work");
    }
    #[test]
    fn an_arrangement_that_cannot_be_read_refuses_a_save_beside_it() {
        let hive_text = "[screen.s1]\nedid_product = A0B4\n[hive.writing]\nname = Writing\n\
            [hive_member.writing.notes]\nmatch_process = notepad.exe\n";
        let place = CapturedPlace {
            screen: 0,
            rect: PlacementRect {
                left: 0,
                top: 0,
                width: 5000,
                height: 10000,
            },
            maximized: false,
        };
        let screens = [SeenScreen {
            record: Some("s1".to_owned()),
            clues: ConnectedScreen::default(),
            name: None,
        }];
        let save = |text: &str| {
            let (store, _) = read(text);
            let hive = store.hives()[0].clone();
            let mut source = Counting(500);
            let context = CaptureContext {
                store: &store,
                screens: &screens,
                saved: "2026-10-09T00:00:00Z".to_owned(),
                source: &mut source,
                held_ids: &[],
            };
            save_arrangement(context, &hive, &[("notes".to_owned(), place.clone(), 1)])
                .map(|operations| operations.len())
                .map_err(|refused| (refused.hive, refused.line))
        };
        let broken =
            format!("{hive_text}[hive_arrangement.writing.a0]\nsetup = screen.s1\nnot a line\n");
        assert_eq!(save(&broken), Err((Some("Writing".to_owned()), 7)));
        let elsewhere = format!("{hive_text}[hive_arrangement.writing.a0]\nsetup = screen.gone\n");
        assert_eq!(save(&elsewhere), Err((Some("Writing".to_owned()), 7)));
        let readable = format!(
            "{hive_text}[hive_arrangement.writing.a0]\nsetup = screen.s1\n\
             [hive_arrangement.writing.b1]\nsetup = screen.s1\nnot a line\n"
        );
        assert!(
            save(&readable).is_ok(),
            "this setup's own arrangement is read, so the save goes into it"
        );
    }
    #[test]
    fn ties_go_to_file_order_and_the_lead_is_passed_over_while_unusable_and_cleared_on_removal() {
        let (store, _) = read(
            "[screen.x]\nedid_product = AAAA\n[screen.y]\nedid_product = BBBB\n\
             [hive.h]\nlead = a\n[hive_member.h.a]\ntitle_rule = any\n\
             [hive_member.h.m]\nmatch_process = m.exe\n\
             [hive_member.h.s]\nmatch_process = m.exe\ntitle_rule = starts_with\ntitle = notes\n\
             [hive_arrangement.h.first]\nsetup = screen.x\n\
             member.m.screen = screen.x\nmember.m.rect = 0, 0, 1, 1\n\
             [hive_arrangement.h.second]\nsetup = screen.y\n\
             member.m.screen = screen.y\nmember.m.rect = 0, 0, 1, 1\n",
        );
        let hive = &store.hives()[0];
        let connected = ["x".to_owned(), "y".to_owned()];
        assert_eq!(
            choose_arrangement(&hive.arrangements, &connected).map(|chosen| chosen.id.as_str()),
            Some("first"),
            "a full tie goes to file order"
        );
        assert_eq!(hive.lead.as_deref(), Some("a"));
        assert_eq!(
            hive.lead_member().map(|member| member.id.as_str()),
            Some("m"),
            "a lead that names no app is passed over"
        );
        assert!(
            hive.members[2].specificity() < hive.members[1].specificity(),
            "a title start is more precise than any title"
        );
        let removed = applied(&store, &remove_from_hive(hive, "a"));
        assert!(
            !removed
                .line_texts()
                .iter()
                .any(|line| line.starts_with("lead")),
            "the lead key goes with the member it named"
        );
    }
}
