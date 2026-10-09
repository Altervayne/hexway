//! The tests of the ask: when a run asks, when it offers Trust and when it can
//! only be run once (a path or a link with no record, or a tile gone since
//! Start opened), an answer that finds what runs changed while it was asked
//! runs nothing, a bar pin trusted on what it runs and on its own record, and
//! how a wait reads.

use super::run_ask_rules::{ask_of, changed_since_asked, untrusted_of};
use crate::config::{TileTarget, store_from_text, untrusted_records, untrusted_tile};
use crate::locale::Catalog;
use crate::ui::copy::seconds_text;
use crate::ui::{AskLine, RunAsk, StartRun};

const FILE: &str = "[command.build]\nkind = run\nprogram = cargo\nargument.1 = build\n\n\
                    [routine.work]\nname = Work\n\n\
                    [routine_step.work.a]\norder = 1\nkind = command\ntarget = command.build\n";

fn routine_run() -> StartRun {
    StartRun::Command {
        target: TileTarget::Routine("work".to_owned()),
        label: "Work".to_owned(),
    }
}

fn path_run(record: Option<&str>) -> StartRun {
    StartRun::Open {
        target: TileTarget::Path("C:\\Windows\\System32\\winver.exe".to_owned()),
        label: "winver".to_owned(),
        record: record.map(str::to_owned),
    }
}

fn lines() -> Vec<AskLine> {
    vec![AskLine {
        text: "Runs cargo build".to_owned(),
        critical: false,
    }]
}

/// The ask for `run`, named `name`, doing `lines()`, in English.
fn ask(
    run: &StartRun,
    name: &str,
    asks_anyway: bool,
    untrusted: Vec<(String, String)>,
) -> Option<RunAsk> {
    ask_of(
        run,
        name,
        lines(),
        asks_anyway,
        untrusted,
        Catalog::english(),
    )
}

fn entry(record: &str, fingerprint: &str) -> (String, String) {
    (record.to_owned(), fingerprint.to_owned())
}

#[test]
fn a_trusted_run_that_cannot_be_undone_still_asks_but_offers_no_trust() {
    assert!(ask(&routine_run(), "Work", false, Vec::new()).is_none());
    let ask = ask(&routine_run(), "Work", true, Vec::new()).expect("an ask");
    assert_eq!(ask.title, "Run Work?");
    assert_eq!(ask.intro, "It will do all of this, in order:");
    assert!(!ask.offers_trust);
    assert!(ask.trust.is_empty());
}

#[test]
fn an_untrusted_run_offers_trust_for_exactly_what_it_shows() {
    let untrusted = vec![entry("routine.work", "aa"), entry("command.build", "bb")];
    let ask = ask(&routine_run(), "Work", false, untrusted.clone()).expect("an ask");
    assert!(ask.intro.starts_with("This is new or changed on this PC."));
    assert!(ask.offers_trust);
    assert_eq!(ask.trust, untrusted);
    assert_eq!(ask.run, routine_run());
}

#[test]
fn a_path_with_no_record_to_trust_can_only_be_run_once() {
    for untrusted in [vec![entry("", "")], vec![entry("tile.gone", "")]] {
        let ask = ask(&path_run(None), "winver", false, untrusted).expect("an ask");
        assert!(!ask.offers_trust);
        assert!(ask.trust.is_empty());
    }
}

#[test]
fn an_answer_runs_nothing_when_what_runs_changed_while_it_was_asked() {
    let store = store_from_text(FILE);
    let target = TileTarget::Routine("work".to_owned());
    let shown = untrusted_records(store.start(), &target, None, &|_, _| false);
    assert_eq!(shown.len(), 2);
    let answered = |record: &str, fingerprint: &str| {
        shown
            .iter()
            .any(|(name, value)| name == record && value == fingerprint)
    };
    let unchanged = untrusted_records(store.start(), &target, None, &answered);
    assert!(!changed_since_asked(&unchanged));
    let edited = store_from_text(&FILE.replace("argument.1 = build", "argument.1 = publish"));
    let now = untrusted_records(edited.start(), &target, None, &answered);
    assert!(changed_since_asked(&now));
    assert!(!changed_since_asked(&[entry("", "")]));
    assert!(!changed_since_asked(&[entry("tile.gone", "")]));
}

#[test]
fn an_app_tile_falling_back_to_its_program_asks_on_its_own_record() {
    let text = "[page.p]\n\n\
                [tile.mine]\nparent = page.p\ntarget = path:C:\\Windows\\System32\\winver.exe\n\n\
                [tile.app]\nparent = page.p\ntarget = app:Contoso.NotInstalled_0000000000000!App\n\
                target_path = C:\\Windows\\System32\\winver.exe\n";
    let store = store_from_text(text);
    let StartRun::Open { target, .. } = path_run(None) else {
        unreachable!()
    };
    let (_, mine) = untrusted_tile(store.start(), "tile.mine", &target, &|_, _| false)
        .expect("a path tile asks");
    let trusted_mine =
        |record: &str, fingerprint: &str| record == "tile.mine" && fingerprint == mine;
    let (record, fallback) = untrusted_tile(store.start(), "tile.app", &target, &trusted_mine)
        .expect("the fallback asks though another tile with that path is trusted");
    assert_eq!(record, "tile.app");
    assert_ne!(fallback, mine);
    let trusted_both = |record: &str, fingerprint: &str| {
        trusted_mine(record, fingerprint) || fingerprint == fallback
    };
    assert!(untrusted_tile(store.start(), "tile.app", &target, &trusted_both).is_none());
    let moved = store_from_text(&text.replace(
        "target_path = C:\\Windows\\System32\\winver.exe",
        "target_path = C:\\Windows\\System32\\cmd.exe",
    ));
    let cmd = TileTarget::Path("C:\\Windows\\System32\\cmd.exe".to_owned());
    assert!(
        untrusted_tile(moved.start(), "tile.app", &cmd, &trusted_both).is_some(),
        "a changed program asks again"
    );
}

#[test]
fn a_wait_reads_to_the_tenth_and_is_never_rounded_up() {
    let waits = [
        (0, "0 s"),
        (1, "under 0.1 s"),
        (40, "under 0.1 s"),
        (99, "under 0.1 s"),
        (100, "0.1 s"),
        (950, "0.9 s"),
        (999, "0.9 s"),
        (1000, "1 s"),
        (1099, "1 s"),
        (1234, "1.2 s"),
        (2000, "2 s"),
        (2500, "2.5 s"),
    ];
    for (milliseconds, text) in waits {
        let shown = seconds_text(milliseconds, Catalog::english());
        assert_eq!(shown, text, "{milliseconds} ms");
    }
}

#[test]
fn a_path_or_a_link_with_no_record_asks_every_time() {
    let store = store_from_text("[page.p]\n");
    let everything = |_: &str, _: &str| true;
    let link = StartRun::Open {
        target: TileTarget::Url("https://example.com".to_owned()),
        label: "Example".to_owned(),
        record: None,
    };
    let elevated = StartRun::OpenElevated {
        target: TileTarget::Path("C:\\Windows\\System32\\winver.exe".to_owned()),
        label: "winver".to_owned(),
        record: None,
    };
    for run in [path_run(None), link, elevated] {
        let untrusted = untrusted_of(store.start(), &[], &run, &everything);
        assert_eq!(untrusted, [entry("", "")]);
        let ask = ask(&run, "it", false, untrusted).expect("it asks");
        assert!(!ask.offers_trust);
    }
    let app = StartRun::Open {
        target: TileTarget::App("Contoso.Tool_0000000000000!App".to_owned()),
        label: "Tool".to_owned(),
        record: None,
    };
    assert!(untrusted_of(store.start(), &[], &app, &|_, _| false).is_empty());
}

#[test]
fn a_tile_gone_between_open_and_click_is_never_trusted() {
    let store = store_from_text("[page.p]\n");
    let run = path_run(Some("tile.gone"));
    let untrusted = untrusted_of(store.start(), &[], &run, &|_, _| true);
    assert_eq!(untrusted, [entry("tile.gone", "")]);
    let ask = ask(&run, "winver", false, untrusted).expect("it asks");
    assert!(!ask.offers_trust);
    assert!(ask.trust.is_empty());
}

#[test]
fn a_path_pin_is_trusted_on_its_own_record_and_on_what_it_runs() {
    let text = "[page.p]\n\n\
                [tile.x]\nparent = page.p\ntarget = path:C:\\Windows\\System32\\winver.exe\n\n\
                [pin.x]\ntarget = path:C:\\Windows\\System32\\winver.exe\n\n\
                [pin.app]\ntarget = app:Contoso.NotInstalled_0000000000000!App\n\
                target_path = C:\\Windows\\System32\\winver.exe\n";
    let store = store_from_text(text);
    let (start, pins) = (store.start(), store.pins());
    let untrusted = untrusted_of(start, pins, &path_run(Some("pin.x")), &|_, _| false);
    let [(record, pin)] = untrusted.as_slice() else {
        panic!("a path pin asks once: {untrusted:?}")
    };
    assert_eq!(record, "pin.x");
    assert!(!pin.is_empty());
    let trusted = |name: &str, fingerprint: &str| name == "pin.x" && fingerprint == pin;
    assert!(untrusted_of(start, pins, &path_run(Some("pin.x")), &trusted).is_empty());
    let tile = untrusted_of(start, pins, &path_run(Some("tile.x")), &|_, _| false);
    assert_ne!(
        &tile[0].1, pin,
        "a tile of the same program is another record"
    );
    let fallback = untrusted_of(start, pins, &path_run(Some("pin.app")), &trusted);
    assert_eq!(fallback[0].0, "pin.app");
    assert_ne!(&fallback[0].1, pin);
    let cmd = StartRun::Open {
        target: TileTarget::Path("C:\\Windows\\System32\\cmd.exe".to_owned()),
        label: "cmd".to_owned(),
        record: Some("pin.x".to_owned()),
    };
    assert!(
        !untrusted_of(start, pins, &cmd, &trusted).is_empty(),
        "another program asks again"
    );
    let gone = untrusted_of(start, pins, &path_run(Some("pin.gone")), &|_, _| true);
    assert_eq!(gone, [entry("pin.gone", "")]);
}
