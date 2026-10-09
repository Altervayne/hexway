//! The window model and the slots built from it, against readings made up in
//! memory: recycled handles, a reconcile that keeps what survives, attention
//! that the active window never shows, slots that keep their order, and the
//! changes that only retitle a window or leave a Store frame unresolved.

pub(in crate::app) use tests::entry_of;

#[cfg(test)]
mod tests {
    use crate::app::windows::grouping::{ListRules, list_slots};
    use crate::app::windows::model::{WindowEntry, WindowModel};
    use crate::app::windows::tracking_rules::{foreign_foreground, is_title_only_change};
    use crate::config::WindowGrouping;
    use crate::platform::{
        ForeignWindow, ProcessFacts, WindowFlags, WindowIdentity, WindowReading,
    };

    fn reading(bits: isize, process_id: u32) -> WindowReading {
        WindowReading {
            window: ForeignWindow::for_test(bits, process_id),
            cloaked: false,
            title: format!("Window {bits}"),
            class_name: "Class".to_owned(),
            flags: WindowFlags::default(),
            screen: Some("\\\\.\\DISPLAY1".to_owned()),
        }
    }

    fn facts(path: &str) -> impl FnMut(u32) -> ProcessFacts + '_ {
        move |process_id| ProcessFacts {
            image_path: path.to_owned(),
            start_time: u64::from(process_id),
        }
    }

    /// An entry for `bits` whose program is `path`.
    pub(in crate::app) fn entry_of(bits: isize, path: &str) -> WindowEntry {
        let mut model = WindowModel::default();
        model.take_reading(reading(bits, 10), &mut facts(path));
        model.entry(bits).cloned().expect("just added")
    }

    #[test]
    fn a_handle_seen_under_another_process_is_a_new_window() {
        let mut model = WindowModel::default();
        let (_, first) = model.take_reading(reading(5, 100), &mut facts("a.exe"));
        let (changed, again) = model.take_reading(reading(5, 100), &mut facts("a.exe"));
        assert!(!changed && again.is_none());
        let (_, recycled) = model.take_reading(reading(5, 200), &mut facts("b.exe"));
        let (first, recycled) = (first.unwrap(), recycled.unwrap());
        assert_ne!(first.generation, recycled.generation);
        assert_eq!(model.entries().len(), 1);
        let stale = WindowIdentity::default();
        assert!(!model.take_identity(first.window, first.generation, stale.clone()));
        assert!(model.take_identity(recycled.window, recycled.generation, stale));
    }

    #[test]
    fn a_reconcile_keeps_survivors_as_they_were_and_orders_newcomers_by_start() {
        let mut model = WindowModel::default();
        model.take_reading(reading(1, 50), &mut facts("a.exe"));
        model.flashed(1);
        model.came_forward(7);
        let wanted = model.reconcile(
            vec![reading(3, 90), reading(1, 50), reading(2, 60)],
            &mut facts("b.exe"),
        );
        let kept = model.entry(1).unwrap();
        assert!(kept.attention);
        let order: Vec<isize> = wanted.iter().map(|wanted| wanted.window.bits()).collect();
        assert_eq!(order, [2, 3]);
        model.reconcile(vec![reading(2, 60)], &mut facts("b.exe"));
        assert!(model.entry(1).is_none() && model.entry(3).is_none());
    }

    #[test]
    fn the_active_window_never_wants_attention_and_coming_forward_ends_it() {
        let mut model = WindowModel::default();
        model.take_reading(reading(1, 10), &mut facts("a.exe"));
        model.take_reading(reading(2, 10), &mut facts("a.exe"));
        model.came_forward(1);
        assert!(!model.flashed(1));
        assert!(model.flashed(2));
        assert!(!model.flashed(2), "a repeated flash is one transition");
        model.came_forward(2);
        assert!(!model.entry(2).unwrap().attention);
        assert_eq!(model.active().map(WindowEntry::bits), Some(2));
        model.came_forward(99);
        assert!(model.active().is_none());
    }

    #[test]
    fn slots_group_by_app_in_first_seen_order_with_pins_first() {
        let mut model = WindowModel::default();
        model.take_reading(reading(1, 10), &mut facts("C:\\Code.exe"));
        model.take_reading(reading(2, 20), &mut facts("C:\\Term.exe"));
        model.take_reading(reading(3, 11), &mut facts("C:\\Code.exe"));
        model.take_reading(reading(4, 30), &mut facts("C:\\Calc.exe"));
        model.release_held();
        let pins = vec!["calc".to_owned(), "notes".to_owned()];
        let pin_of =
            |entry: &WindowEntry| (entry.process.image_path == "C:\\Calc.exe").then_some(0);
        let rules = ListRules {
            grouping: WindowGrouping::App,
            pins: &pins,
            on_this_bar: &|_| true,
            pin_of: &pin_of,
        };
        let slots = list_slots(&model, &rules);
        let windows: Vec<Vec<isize>> = slots.iter().map(|slot| slot.windows.clone()).collect();
        assert_eq!(windows, [vec![4], vec![], vec![1, 3], vec![2]]);
        assert_eq!(slots[1].pin, Some(1));
        let retitled = WindowReading {
            title: "Another".to_owned(),
            ..reading(1, 10)
        };
        model.take_reading(retitled, &mut facts("C:\\Code.exe"));
        assert_eq!(
            list_slots(&model, &rules),
            slots,
            "a title change moves nothing"
        );
        let per_window = ListRules {
            grouping: WindowGrouping::Window,
            ..rules
        };
        assert_eq!(list_slots(&model, &per_window).len(), 5);
    }

    #[test]
    fn held_and_cloaked_windows_have_no_button() {
        let mut model = WindowModel::default();
        model.take_reading(reading(1, 10), &mut facts("a.exe"));
        let rules = ListRules {
            grouping: WindowGrouping::App,
            pins: &[],
            on_this_bar: &|_| true,
            pin_of: &|_| None,
        };
        assert!(list_slots(&model, &rules).is_empty());
        model.release_held();
        assert_eq!(list_slots(&model, &rules).len(), 1);
        let cloaked = WindowReading {
            cloaked: true,
            ..reading(1, 10)
        };
        model.take_reading(cloaked, &mut facts("a.exe"));
        assert!(list_slots(&model, &rules).is_empty());
    }

    #[test]
    fn a_handle_seen_again_in_the_same_process_after_it_went_is_a_new_window() {
        let mut model = WindowModel::default();
        let (_, first) = model.take_reading(reading(5, 100), &mut facts("a.exe"));
        assert!(model.remove(5));
        let (_, again) = model.take_reading(reading(5, 100), &mut facts("a.exe"));
        let (first, again) = (first.unwrap(), again.unwrap());
        assert_eq!(first.window, again.window);
        assert_ne!(first.generation, again.generation);
        let identity = WindowIdentity {
            app_user_model_id: Some("Stale.App".to_owned()),
            hosted_image_path: None,
            explorer_folder: None,
        };
        assert!(!model.take_identity(first.window, first.generation, identity));
        let entry = model.entry(5).unwrap();
        assert!(
            entry.identity.is_none(),
            "the old window's outcome is dropped"
        );
    }

    #[test]
    fn hexways_own_windows_never_come_forward() {
        let ours = |bits: isize| bits == 2 || bits == 4;
        assert_eq!(foreign_foreground(vec![1, 2, 3, 4], ours), [1, 3]);
        assert!(foreign_foreground(vec![2], ours).is_empty());
    }

    #[test]
    fn a_surface_or_nothing_coming_forward_keeps_the_last_window_in_front() {
        let mut model = WindowModel::default();
        model.take_reading(reading(1, 10), &mut facts("cmd.exe"));
        model.take_reading(reading(3, 11), &mut facts("cmd.exe"));
        model.came_forward(1);
        let ours = |bits: isize| bits == 9;
        for bits in foreign_foreground(vec![9, 0, 9], ours) {
            model.came_forward(bits);
        }
        assert_eq!(model.active().map(WindowEntry::bits), Some(1));
    }

    #[test]
    fn only_a_change_of_title_alone_counts_as_a_retitle() {
        let mut model = WindowModel::default();
        model.take_reading(reading(1, 10), &mut facts("a.exe"));
        let retitled = WindowReading {
            title: "Another".to_owned(),
            ..reading(1, 10)
        };
        assert!(is_title_only_change(&model, &retitled));
        assert!(!is_title_only_change(&model, &reading(1, 10)));
        let moved = WindowReading {
            screen: Some("DISPLAY2".to_owned()),
            ..retitled.clone()
        };
        assert!(!is_title_only_change(&model, &moved));
        assert!(!is_title_only_change(&model, &reading(9, 10)));
    }

    #[test]
    fn a_store_frame_without_its_app_is_asked_again_until_it_has_one() {
        let mut model = WindowModel::default();
        let frame = WindowReading {
            class_name: "ApplicationFrameWindow".to_owned(),
            ..reading(1, 10)
        };
        let (_, wanted) = model.take_reading(frame, &mut facts("ApplicationFrameHost.exe"));
        let wanted = wanted.unwrap();
        model.take_identity(wanted.window, wanted.generation, WindowIdentity::default());
        assert!(model.unresolved_frame(1).is_some());
        let found = WindowIdentity {
            app_user_model_id: Some("Microsoft.WindowsCalculator!App".to_owned()),
            hosted_image_path: None,
            explorer_folder: None,
        };
        model.take_identity(wanted.window, wanted.generation, found);
        assert!(model.unresolved_frame(1).is_none());
        model.take_reading(reading(2, 10), &mut facts("a.exe"));
        assert!(model.unresolved_frame(2).is_none(), "only a Store frame");
    }
}
