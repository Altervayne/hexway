//! The watch over Windows' own clipboard calls, on a clipboard of the tests'
//! own (`private_station`).

// -- Crate Imports --
use super::private_station::{run_apart, run_part};
use std::time::Duration;

#[test]
fn windows_reports_each_copy_once_and_a_marked_one_is_left_out() {
    run_apart("copies_are_followed");
}

#[test]
fn a_copy_left_out_stays_so_when_windows_has_it_rendered() {
    run_apart("late_rendering_records_nothing_left_out");
}

#[test]
fn an_excluded_program_gone_at_once_leaves_nothing() {
    run_apart("a_short_lived_program_is_left_out");
}

#[test]
fn a_hung_program_holds_neither_the_clipboard_nor_the_drop() {
    run_apart("a_hung_program_holds_nothing");
}

#[test]
fn a_closing_program_records_nothing_left_out_however_it_renders() {
    run_apart("closing_programs_record_nothing_left_out");
}

#[test]
fn a_stuck_part_is_killed() {
    assert!(run_part("a_part_that_never_ends", Duration::from_millis(500)).is_none());
}

/// Each runs in its own process, on its own window station.
mod parts {
    // -- Std Imports --
    use std::sync::atomic::Ordering;
    use std::time::{Duration, Instant};

    // -- Crate Imports --
    use crate::platform::clipboard::{clipboard_sequence, keep_out_of_history};
    use crate::platform::clipboard_watch::private_station::{assert_private, enter, enter_thread, is_part};
    use crate::platform::clipboard_watch::station_programs::{
        Closing, PATIENCE, copy, hung_program, late_program, paste, program_with_formats, pump, put_text, text,
    };
    use crate::platform::clipboard_watch::watch_thread::{MessageWindow, run_clipboard_thread};
    use crate::platform::clipboard_watch::{Captures, ClipboardWatch, WatchRules};

    /// Long enough for a burst to settle and its copy to be looked at.
    const SETTLES: u64 = 1500;

    fn keeping_all() -> WatchRules {
        WatchRules { keep_rich: true, keep_images: true, keep_files: true, most_item_bytes: 1000, ..WatchRules::default() }
    }

    /// Rules that exclude this very program, which makes the copies.
    fn excluding_itself() -> WatchRules {
        let program = std::env::current_exe().unwrap();
        WatchRules { excluded: vec![program.file_name().unwrap().to_string_lossy().into_owned()], ..keeping_all() }
    }

    fn start(rules: WatchRules) -> ClipboardWatch {
        assert_private();
        let deadline = Instant::now() + PATIENCE;
        let watch = ClipboardWatch::on_thread(rules, |shared| {
            enter_thread();
            run_clipboard_thread(&shared, &|| {});
        })
        .expect("the thread starts");
        while watch.shared.window.load(Ordering::SeqCst) == 0 {
            assert!(!watch.has_failed() && Instant::now() < deadline, "the watch listens");
            std::thread::sleep(Duration::from_millis(5));
        }
        watch
    }

    fn wait_for_captures(watch: &ClipboardWatch) -> Captures {
        let deadline = Instant::now() + PATIENCE;
        loop {
            let taken = watch.take_captures();
            if !taken.captures.is_empty() || taken.dropped > 0 || Instant::now() > deadline {
                return taken;
            }
            pump(10);
        }
    }

    fn assert_nothing(watch: &ClipboardWatch, when: &str) {
        pump(SETTLES);
        let taken = watch.take_captures();
        assert!(taken.captures.is_empty() && taken.dropped == 0, "{when}: {taken:?}");
    }

    #[test]
    #[ignore = "a part of a test above, which runs it in a process of its own"]
    fn copies_are_followed() {
        if !enter() {
            return;
        }
        let window = MessageWindow::create().expect("a window");
        copy(window.0, || put_text("held at the start"));
        let watch = start(keeping_all());
        copy(window.0, || {
            put_text("kept out");
            keep_out_of_history().expect("the marker is put");
        });
        assert_nothing(&watch, "a marked copy");
        copy(window.0, || put_text("first copy"));
        let taken = wait_for_captures(&watch);
        assert_eq!((taken.captures.len(), taken.dropped), (1, 0));
        let mut expected = text("first copy");
        expected.truncate(expected.len() - 2);
        assert_eq!(taken.captures[0].formats[0].bytes, expected);
        assert!(taken.captures[0].source.is_some(), "this program owns the clipboard");
        assert_nothing(&watch, "the same copy again");

        // Late rendering moves the number as the watch reads: still one copy.
        let late = late_program();
        let taken = wait_for_captures(&watch);
        assert_eq!((taken.captures.len(), taken.captures[0].formats.len()), (1, 1), "the text, not its picture");
        assert_nothing(&watch, "the copy it rendered");
        drop(late);
    }

    #[test]
    #[ignore = "a part of a test above, which runs it in a process of its own"]
    fn late_rendering_records_nothing_left_out() {
        if !enter() {
            return;
        }
        // The clipboard holds a copy as the watch starts.
        let window = late_program();
        let watch = start(keeping_all());
        assert_nothing(&watch, "what the clipboard held at the start");
        drop(window);
        assert_nothing(&watch, "it is rendered as its program closes");
        drop(watch);

        let watch = start(excluding_itself());
        let window = late_program();
        assert_nothing(&watch, "an excluded copy");
        assert!(paste());
        assert_nothing(&watch, "an excluded copy, pasted");
        drop(window);
        assert_nothing(&watch, "an excluded copy, its program closed");
        drop(watch);

        for pasted_first in [true, false] {
            let watch = start(WatchRules { paused: true, ..keeping_all() });
            let window = late_program();
            assert_nothing(&watch, "a copy during a pause");
            watch.set_rules(keeping_all());
            if pasted_first {
                assert!(paste());
                assert_nothing(&watch, "it is pasted after the pause");
            }
            drop(window);
            assert_nothing(&watch, "its program closes after the pause");
            let window = MessageWindow::create().expect("a window");
            copy(window.0, || put_text("new"));
            assert_eq!(wait_for_captures(&watch).captures.len(), 1, "the next copy is read");
            // The same window again, after a pause: a new copy all the same.
            watch.set_rules(WatchRules { paused: true, ..keeping_all() });
            copy(window.0, || put_text("paused"));
            assert_nothing(&watch, "another copy during a pause");
            watch.set_rules(keeping_all());
            copy(window.0, || put_text("after"));
            assert_eq!(wait_for_captures(&watch).captures.len(), 1, "the same window's next copy is read");
        }
    }

    #[test]
    #[ignore = "a part of a test above, which runs it in a process of its own"]
    fn closing_programs_record_nothing_left_out() {
        if !enter() {
            return;
        }
        let watch = start(keeping_all());
        let next = MessageWindow::create().expect("a window");
        for (count, closing) in [
            (1, Closing::RendersAll),
            (2, Closing::RendersAll),
            (5, Closing::RendersAll),
            (8, Closing::RendersAll),
            (20, Closing::RendersAll),
            (20, Closing::RendersOne),
            (20, Closing::EmptiesFirst),
        ] {
            watch.set_rules(WatchRules { paused: true, ..keeping_all() });
            let from = clipboard_sequence();
            let window = program_with_formats(count, closing);
            assert_eq!(clipboard_sequence().wrapping_sub(from), count + 1, "a copy of {count} formats");
            pump(500);
            watch.set_rules(keeping_all());
            let from = clipboard_sequence();
            drop(window);
            if closing == Closing::RendersAll {
                assert_eq!(clipboard_sequence().wrapping_sub(from), count, "{count} formats rendered");
            }
            pump(500);
            // The next copy says when the watch is past the one before.
            copy(next.0, || put_text("next"));
            let taken = wait_for_captures(&watch);
            assert_eq!(taken.captures.len(), 1, "{count} formats: {taken:?}");
            assert_eq!(taken.captures[0].formats[0].bytes.len(), 8, "the next copy's text");
        }
    }

    #[test]
    #[ignore = "a part of a test above, which kills it"]
    fn a_part_that_never_ends() {
        while is_part() {
            std::thread::sleep(Duration::from_secs(1));
        }
    }

    #[test]
    #[ignore = "a part of a test above, which runs it in a process of its own"]
    fn a_short_lived_program_is_left_out() {
        if !enter() {
            return;
        }
        let watch = start(excluding_itself());
        let window = MessageWindow::create().expect("a window");
        copy(window.0, || put_text("secret"));
        std::thread::sleep(Duration::from_millis(10));
        drop(window);
        pump(SETTLES);
        // On a busy PC the window can go before the watch hears of its copy at
        // all: nobody was then ever seen to own it, and it is kept.
        let taken = watch.take_captures();
        let unseen = taken.captures.iter().all(|capture| capture.source.is_none());
        assert!(unseen, "a copy of the excluded program: {taken:?}");
        println!("left out: {}", taken.captures.is_empty());
    }

    #[test]
    #[ignore = "a part of a test above, which runs it in a process of its own"]
    fn a_hung_program_holds_nothing() {
        if !enter() {
            return;
        }
        // Windows calls it hung after 5 seconds.
        let watch = start(keeping_all());
        let (hung, copied, release) = hung_program(Duration::from_secs(8));
        assert!(copied.recv().unwrap(), "Windows calls it hung");
        let taken = wait_for_captures(&watch);
        assert_eq!((taken.captures.len(), taken.dropped), (0, 1), "not asked, and counted: {taken:?}");
        assert!(!hung.is_finished());
        drop(release);
        hung.join().unwrap();

        // It stops answering just as it copies: the watch is held in its read,
        // and the drop is not.
        let (hung, copied, release) = hung_program(Duration::ZERO);
        copied.recv().unwrap();
        std::thread::sleep(Duration::from_millis(300));
        let from = Instant::now();
        drop(watch);
        println!("the drop took {:?}", from.elapsed());
        assert!(!hung.is_finished());
        drop(release);
        hung.join().unwrap();
    }
}
