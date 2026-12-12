//! The touches' verdicts on fake observations, one row at a time: each holds
//! on what Windows answers today and fails on what a changed Windows would
//! answer, a forced failure fails exactly its own touch, and the forced
//! touch is read from its variable's value by name alone.

// -- Std Imports --
use std::time::Duration;

// -- Crate Imports --
use super::touch_check::{
    COMMAND_WAIT, CommandStep, ShellTouch, TouchOutcome, UNHEARD_LIMIT, UNHEARD_SPAN, UnheardShows, forced_touch_of, judge_appbar_copy,
    judge_icon_probe, judge_tray_command, touch_detail, touch_failed_line, verdict,
};
use crate::platform::{CopyReading, ScreenRectangle, SystemPanel, TrayCommandLook};
use crate::tray::{IconMessage, IconProbe, PROBE_STATE, PROBE_UID, ProbeLook, RectPart, RectRequest, TrayCommand};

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

fn probe(answers: [usize; 2]) -> IconProbe {
    let rect = RectRequest { part: RectPart::Size, owner: 9, uid: PROBE_UID, guid: Some(GUID) };
    let icons = vec![(Ok(message(TrayCommand::Add)), answers[0]), (Ok(message(TrayCommand::Delete)), answers[1])];
    IconProbe { owner: 9, guid: GUID, look: ProbeLook { icons, rects: vec![Ok(rect)] } }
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
    assert_eq!(judge_icon_probe(&probe([1, 1]), None), Ok(()));
    assert_eq!(judge_icon_probe(&probe([1, 0]), None), Err(ShellTouch::Forwarding), "Explorer refused the delete");
    assert_eq!(judge_icon_probe(&probe([0, 1]), None), Err(ShellTouch::Forwarding), "Explorer refused the add");
    let mut unread = probe([1, 1]);
    unread.look.icons[0].0 = Err(crate::tray::Refusal::Size);
    assert_eq!(judge_icon_probe(&unread, None), Err(ShellTouch::IconLayouts));
    let mut moved = probe([0, 0]);
    moved.owner = 10;
    assert_eq!(judge_icon_probe(&moved, None), Err(ShellTouch::IconLayouts), "its layout first");
    assert_eq!(judge_icon_probe(&probe([1, 1]), Some(ShellTouch::Forwarding)), Err(ShellTouch::Forwarding));
    assert_eq!(judge_icon_probe(&probe([1, 1]), Some(ShellTouch::IconLayouts)), Err(ShellTouch::IconLayouts));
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
