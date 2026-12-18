//! The touches' verdicts on fake observations, one row at a time: each holds
//! on what Windows answers today and fails on what a changed Windows would
//! answer, a probe heard only in part or sent while Hexway's tray window did
//! not stay first is inconclusive and sent once more, a forced failure fails
//! exactly its own touch, and the forced touch is read from its variable's
//! value by name alone.

// -- Std Imports --
use std::time::Duration;

// -- Crate Imports --
use super::probe_check::{ProbeDoubt, ProbeVerdict, judge_icon_probe, judge_icon_probes, touch_inconclusive_line};
use super::touch_check::{
    COMMAND_WAIT, CommandStep, ShellTouch, TouchOutcome, UNHEARD_LIMIT, UNHEARD_SPAN, UnheardShows, forced_touch_of, judge_appbar_copy,
    judge_tray_command, taskbar_not_ready_line, touch_detail, touch_failed_line, verdict,
};
use crate::platform::{CopyReading, ScreenRectangle, SystemPanel, TrayCommandLook};
use crate::tray::{IconMessage, IconProbe, PROBE_STATE, PROBE_UID, ProbeCalls, ProbeLook, ProbePlace, RectPart, RectRequest, TrayCommand};

const SECOND: Duration = Duration::from_secs(1);
const GUID: u128 = 0x1234_5678_9ABC_DEF0_0FED_CBA9_8765_4321;

fn message(command: TrayCommand) -> IconMessage {
    IconMessage {
        command,
        owner: 9,
        uid: PROBE_UID,
        guid: Some(GUID),
        callback: None,
        icon: None,
        tip: None,
        state: Some((PROBE_STATE, PROBE_STATE)),
        balloon: None,
        version: None,
        shows_tip: false,
        program: None,
    }
}

/// The probe as the tray notes it once every call came back, Explorer
/// answering the add and the delete with `answers`.
fn probe(answers: [Option<usize>; 2]) -> IconProbe {
    let rect = RectRequest { part: RectPart::Size, owner: 9, uid: PROBE_UID, guid: Some(GUID) };
    let icons = vec![(Ok(message(TrayCommand::Add)), answers[0]), (Ok(message(TrayCommand::Delete)), answers[1])];
    let look = ProbeLook { icons, rects: vec![Ok(rect)] };
    IconProbe { owner: 9, guid: GUID, replied: [true, true], look, calls: ProbeCalls::default(), place: ProbePlace::Held }
}

/// The probe with its delete not noted yet, shell32 having given up on it.
fn late_probe() -> IconProbe {
    let mut late = probe([Some(1), Some(1)]);
    late.look.icons.truncate(1);
    late.replied[1] = false;
    late
}

#[test]
fn a_forced_failure_is_read_by_the_touch_s_name_and_nothing_else() {
    assert_eq!(forced_touch_of(Some("appbar_copy")), Some(ShellTouch::AppbarCopy));
    assert_eq!(forced_touch_of(Some(" Show_Events ")), Some(ShellTouch::ShowEvents));
    assert_eq!(forced_touch_of(Some("keyboard_back")), Some(ShellTouch::KeyboardBack));
    for other in ["", "appbar", "appbar_copy,taskband", "1", "auto hide"] {
        assert_eq!(forced_touch_of(Some(other)), None, "{other:?}");
    }
    assert_eq!(forced_touch_of(None), None);
    let names: Vec<&str> = ShellTouch::ALL.iter().map(|touch| touch.name()).collect();
    for (index, name) in names.iter().enumerate() {
        assert_eq!(forced_touch_of(Some(name)), Some(ShellTouch::ALL[index]), "every touch can be forced");
        assert!(!names[index + 1..].contains(name), "{name} is named once");
    }
}

#[test]
fn a_verdict_fails_on_what_was_seen_or_on_its_own_forced_failure_only() {
    assert_eq!(verdict(ShellTouch::FirstTray, true, None), Ok(()));
    assert_eq!(verdict(ShellTouch::FirstTray, false, None), Err(ShellTouch::FirstTray), "Explorer's tray stayed first");
    assert_eq!(verdict(ShellTouch::FirstTray, true, Some(ShellTouch::FirstTray)), Err(ShellTouch::FirstTray));
    assert_eq!(verdict(ShellTouch::FirstTray, true, Some(ShellTouch::Taskband)), Ok(()), "another touch's force");
}

#[test]
fn the_appbar_copy_holds_only_when_every_message_came_back_alike_both_ways() {
    let taskbar = ScreenRectangle { left: 0, top: 1032, right: 1920, bottom: 1080 };
    let band = ScreenRectangle { left: 0, top: 984, right: 1920, bottom: 1032 };
    let agreed = [
        CopyReading { through_shell: taskbar, through_copy: Some(taskbar) },
        CopyReading { through_shell: band, through_copy: Some(band) },
    ];
    assert_eq!(judge_appbar_copy(&agreed, None), Ok(()));
    let empty = ScreenRectangle { left: 0, top: 0, right: 0, bottom: 0 };
    let unread = [CopyReading { through_shell: taskbar, through_copy: Some(empty) }];
    assert_eq!(judge_appbar_copy(&unread, None), Err(ShellTouch::AppbarCopy), "Explorer left the section as it was sent");
    let lost = [CopyReading { through_shell: band, through_copy: None }];
    assert_eq!(judge_appbar_copy(&lost, None), Err(ShellTouch::AppbarCopy), "the copy did not land");
    assert_eq!(judge_appbar_copy(&[], None), Ok(()), "no bar, nothing asked");
    assert_eq!(judge_appbar_copy(&agreed, Some(ShellTouch::AppbarCopy)), Err(ShellTouch::AppbarCopy));
}

#[test]
fn the_probe_names_its_layouts_before_its_forwarding() {
    assert_eq!(judge_icon_probe(&probe([Some(1), Some(1)]), None), Ok(ProbeVerdict::Held));
    assert_eq!(judge_icon_probe(&probe([Some(1), Some(0)]), None), Err(ShellTouch::Forwarding), "Explorer refused the delete");
    assert_eq!(judge_icon_probe(&probe([Some(0), Some(1)]), None), Err(ShellTouch::Forwarding), "Explorer refused the add");
    let mut unread = probe([Some(1), Some(1)]);
    unread.look.icons[0].0 = Err(crate::tray::Refusal::Size);
    assert_eq!(judge_icon_probe(&unread, None), Err(ShellTouch::IconLayouts), "a payload the tray refused to decode");
    let mut moved = probe([Some(0), Some(0)]);
    moved.owner = 10;
    assert_eq!(judge_icon_probe(&moved, None), Err(ShellTouch::IconLayouts), "its layout first");
    let probe = probe([Some(1), Some(1)]);
    assert_eq!(judge_icon_probe(&probe, Some(ShellTouch::Forwarding)), Err(ShellTouch::Forwarding));
    assert_eq!(judge_icon_probe(&probe, Some(ShellTouch::IconLayouts)), Err(ShellTouch::IconLayouts));
}

#[test]
fn a_probe_heard_only_in_part_is_inconclusive_unless_forced() {
    let late = Ok(ProbeVerdict::Inconclusive(ShellTouch::IconLayouts, ProbeDoubt::Unanswered));
    assert_eq!(judge_icon_probe(&late_probe(), None), late);
    let mut unknown = late_probe();
    unknown.replied[1] = true;
    assert_eq!(judge_icon_probe(&unknown, None), Err(ShellTouch::IconLayouts), "the tray replied to a delete it did not know");
    let unanswered = probe([Some(1), None]);
    let unheard = Ok(ProbeVerdict::Inconclusive(ShellTouch::Forwarding, ProbeDoubt::Unanswered));
    assert_eq!(judge_icon_probe(&unanswered, None), unheard, "no answer in time");
    assert_eq!(judge_icon_probe(&late_probe(), Some(ShellTouch::IconLayouts)), Err(ShellTouch::IconLayouts));
    assert_eq!(judge_icon_probe(&late_probe(), Some(ShellTouch::Forwarding)), Err(ShellTouch::Forwarding));
    assert_eq!(judge_icon_probe(&unanswered, Some(ShellTouch::Forwarding)), Err(ShellTouch::Forwarding));
}

#[test]
fn an_inconclusive_probe_is_sent_once_more_and_the_second_one_stands() {
    let judged = |probes: Vec<IconProbe>| {
        let mut sent = probes.into_iter();
        let mut count = 0;
        let verdict = judge_icon_probes(
            || {
                count += 1;
                sent.next().unwrap_or_else(late_probe)
            },
            None,
        );
        (verdict, count)
    };
    assert_eq!(judged(vec![probe([Some(1), Some(1)])]), (Ok(ProbeVerdict::Held), 1));
    assert_eq!(judged(vec![late_probe(), probe([Some(1), Some(1)])]), (Ok(ProbeVerdict::Held), 2), "the retry completes");
    let still = Ok(ProbeVerdict::Inconclusive(ShellTouch::IconLayouts, ProbeDoubt::Unanswered));
    assert_eq!(judged(vec![late_probe(), late_probe(), probe([Some(1), Some(1)])]), (still, 2), "once more only");
    assert_eq!(judged(vec![probe([None, Some(1)]), probe([Some(1), Some(0)])]), (Err(ShellTouch::Forwarding), 2));
    assert_eq!(judged(vec![probe([Some(0), Some(1)])]), (Err(ShellTouch::Forwarding), 1), "a FALSE is not retried");
    let line = touch_inconclusive_line(ShellTouch::Forwarding, Some(26100), ProbeDoubt::Unanswered);
    assert!(line.starts_with("hexway: self-check: forwarding could not be checked on Windows build 26100") && !line.contains('\n'));
}

/// The probe whose add went to Explorer's tray, which took it, while
/// Hexway's tray noted its rect request and its delete.
fn raced_probe(place: ProbePlace) -> IconProbe {
    let mut raced = probe([Some(1), Some(1)]);
    raced.look.icons = raced.look.icons.split_off(1);
    raced.place = place;
    raced
}

#[test]
fn a_probe_sent_while_hexway_s_tray_did_not_stay_first_is_inconclusive_never_a_failure() {
    assert_eq!(judge_icon_probe(&raced_probe(ProbePlace::Held), None), Err(ShellTouch::IconLayouts), "first throughout: judged");
    let moved = Ok(ProbeVerdict::Inconclusive(ShellTouch::IconLayouts, ProbeDoubt::TrayMoved));
    assert_eq!(judge_icon_probe(&raced_probe(ProbePlace::Lost), None), moved, "demoted during the probe");
    let mut unsent = late_probe();
    (unsent.look.icons, unsent.look.rects, unsent.replied, unsent.place) = (Vec::new(), Vec::new(), [false, false], ProbePlace::Unsettled);
    let unsettled = Ok(ProbeVerdict::Inconclusive(ShellTouch::IconLayouts, ProbeDoubt::TrayUnsettled));
    assert_eq!(judge_icon_probe(&unsent, None), unsettled, "first place never settled");
    let mut whole = probe([Some(1), Some(1)]);
    whole.place = ProbePlace::Lost;
    assert_eq!(judge_icon_probe(&whole, None), Ok(ProbeVerdict::Held), "every call reached Hexway's tray all the same");
    let forced = Some(ShellTouch::IconLayouts);
    assert_eq!(judge_icon_probe(&raced_probe(ProbePlace::Lost), forced), Err(ShellTouch::IconLayouts), "a forced failure still fails");
    let mut sent = vec![raced_probe(ProbePlace::Lost), late_probe()].into_iter();
    assert_eq!(judge_icon_probes(|| sent.next().unwrap_or_else(late_probe), None), moved, "the doubt that was not an unanswered call");
    let mut sent = vec![raced_probe(ProbePlace::Lost), probe([Some(1), Some(1)])].into_iter();
    assert_eq!(judge_icon_probes(|| sent.next().unwrap_or_else(late_probe), None), Ok(ProbeVerdict::Held), "the retry settles it");
    let line = touch_inconclusive_line(ShellTouch::IconLayouts, Some(26100), ProbeDoubt::TrayMoved);
    assert!(line.ends_with("Hexway's tray window lost first place while the probe icon was sent, so it is taken to hold"), "{line}");
}

#[test]
fn more_unheard_shows_than_the_limit_within_the_span_give_the_hold_up() {
    let mut shows = UnheardShows::default();
    for at in 0..UNHEARD_LIMIT as u32 {
        shows.note(1, at * SECOND);
    }
    assert!(!shows.too_many(10 * SECOND), "{UNHEARD_LIMIT} is not over the limit");
    shows.note(1, 20 * SECOND);
    assert!(shows.too_many(20 * SECOND), "one more within the span");
    assert!(!shows.too_many(UNHEARD_SPAN + 5 * SECOND), "the first ones aged out");
    let mut spread = UnheardShows::default();
    for minute in 0..30u32 {
        spread.note(2, minute * UNHEARD_SPAN / 2);
        assert!(!spread.too_many(minute * UNHEARD_SPAN / 2), "two each half span never adds up");
    }
    let mut burst = UnheardShows::default();
    burst.note(u32::MAX, SECOND);
    assert!(burst.too_many(SECOND), "one look finding many");
}

fn command_look(panel: SystemPanel, waited: Duration, desktop: (bool, bool), dialog: bool) -> TrayCommandLook {
    TrayCommandLook { panel, waited, desktop_before: desktop.0, desktop_now: desktop.1, explorer_dialog_now: dialog }
}

#[test]
fn a_tray_command_opened_what_it_opens_within_its_wait_or_fails() {
    let early = COMMAND_WAIT / 2;
    let run = |waited, dialog| judge_tray_command(&command_look(SystemPanel::RunDialog, waited, (false, false), dialog), None);
    assert_eq!(run(early, true), CommandStep::Opened);
    assert_eq!(run(early, false), CommandStep::Waiting);
    assert_eq!(run(COMMAND_WAIT, false), CommandStep::Failed, "no dialog of Explorer's in a second");
    let desktop = |waited, seen| judge_tray_command(&command_look(SystemPanel::Desktop, waited, seen, false), None);
    assert_eq!(desktop(early, (false, true)), CommandStep::Opened);
    assert_eq!(desktop(COMMAND_WAIT, (false, false)), CommandStep::Failed);
    assert_eq!(desktop(COMMAND_WAIT, (true, false)), CommandStep::Opened, "bringing the windows back cannot be told");
    let forced = command_look(SystemPanel::RunDialog, COMMAND_WAIT, (false, false), true);
    assert_eq!(judge_tray_command(&forced, Some(ShellTouch::TrayCommands)), CommandStep::Failed);
}

#[test]
fn a_failed_check_says_its_touch_its_build_and_what_followed_in_one_line() {
    assert_eq!(
        touch_failed_line(ShellTouch::AppbarCopy, Some(26100), TouchOutcome::NotHidden),
        "hexway: self-check: appbar_copy no longer works as Hexway expects on Windows build 26100, so the Windows taskbar was not hidden"
    );
    assert_eq!(
        touch_failed_line(ShellTouch::ShowEvents, None, TouchOutcome::GivenBack),
        "hexway: self-check: show_events no longer works as Hexway expects on Windows build unread, so the Windows taskbar is given back"
    );
    let chord = touch_failed_line(ShellTouch::TrayCommands, Some(26200), TouchOutcome::ChordInstead);
    assert!(chord.ends_with("so the desktop and the Run dialog open by their shortcuts for this session"));
    let badges = touch_failed_line(ShellTouch::Taskband, Some(26200), TouchOutcome::BadgesOff);
    assert!(badges.contains("taskband") && badges.contains("26200") && !badges.contains('\n'));
    assert_eq!(touch_detail(ShellTouch::FirstTray, Some(26100)), "(touch=first_tray build=26100)");
}

#[test]
fn a_start_refused_while_explorer_had_just_started_says_its_taskbar_was_not_ready_not_that_windows_changed() {
    let line = taskbar_not_ready_line(ShellTouch::HideWindows, Some(26300), 4);
    assert_eq!(
        line,
        "hexway: Explorer had just started and its taskbar was not ready yet after 4 tries (hide_windows on Windows build 26300), so the Windows taskbar was not hidden"
    );
    assert!(!line.contains("no longer works") && line.is_ascii());
    assert!(taskbar_not_ready_line(ShellTouch::AutoHide, None, 1).contains("auto_hide on Windows build unread"));
}
