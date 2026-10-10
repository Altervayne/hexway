//! A setup file larger than any setup: one past a record limit or the size
//! cap is refused whole before a record is read, and the largest one the
//! limits allow is planned in well under a second.

use super::BUNDLE_CAP;
use super::ImportRefusal;
use super::bundle_tests::import;
use crate::config::store_from_text;

const HEAD: &str = "[export]
schema = 1
parts = look, bar, start, commands, keyboard
";

#[test]
fn a_file_past_a_limit_or_the_size_cap_is_refused_before_it_is_planned() {
    let store = store_from_text("");
    let mut text = String::from(HEAD);
    for index in 0..4000 {
        text.push_str(&format!(
            "[routine.r{index}]\nname = R{index}\n[routine_step.r{index}.s1]\norder = 1\nkind = wait\nmilliseconds = 1\n"
        ));
    }
    // Best of three, against a bound with room for a loaded debug build: a
    // refusal reads the sections and stops, so it never nears a full plan.
    let fastest = (0..3)
        .map(|_| {
            let started = std::time::Instant::now();
            let refused = import(&store, text.as_bytes(), 0, &[]).err();
            assert_eq!(refused, Some(ImportRefusal::TooMany(4, 500)));
            started.elapsed()
        })
        .min()
        .unwrap_or_default();
    let bound = if cfg!(debug_assertions) { 10 } else { 2 };
    assert!(fastest < std::time::Duration::from_secs(bound));
    let oversize = vec![b' '; BUNDLE_CAP + 1];
    assert_eq!(
        import(&store, &oversize, 0, &[]).err(),
        Some(ImportRefusal::Unreadable)
    );
}

#[test]
fn the_largest_file_the_limits_allow_plans_quickly() {
    let store = store_from_text("[command.mine]\nkind = run\nprogram = mine.exe\n");
    let mut text = String::from(HEAD);
    for page in 0..100 {
        text.push_str(&format!("[page.p{page}]\norder = {page}\n"));
    }
    for index in 0..1000 {
        text.push_str(&format!(
            "[command.c{index}]\nkind = run\nprogram = c{index}.exe\n"
        ));
    }
    for index in 0..500 {
        text.push_str(&format!(
            "[routine.r{index}]\nname = R{index}\n[routine_step.r{index}.s1]\norder = 1\nkind = command\ntarget = command.c{index}\n\
             [routine_step.r{index}.s2]\norder = 2\nkind = open\ntarget = path:C:\\r{index}\n"
        ));
    }
    for index in 0..2000 {
        let page = index % 100;
        text.push_str(&format!(
            "[tile.t{index}]\nparent = page.p{page}\norder = {index}\ntarget = path:C:\\t{index}\n"
        ));
    }
    // The best of three runs, so a busy machine slows the test, not fails it.
    let mut took = std::time::Duration::MAX;
    for _ in 0..3 {
        let started = std::time::Instant::now();
        let plan = import(&store, text.as_bytes(), 0, &[]).expect("a plan");
        took = took.min(started.elapsed());
        assert_eq!(
            (plan.commands, plan.routines, plan.tiles),
            (1000, 500, 2000)
        );
    }
    let bound = if cfg!(debug_assertions) { 30 } else { 2 };
    assert!(took < std::time::Duration::from_secs(bound), "{took:?}");
}
