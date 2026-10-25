//! The model of live icons: who an icon belongs to, the GUID bound to the
//! process and program that added it, ghosts, the caps, balloons, and what
//! each change asks of the bar. Processes and windows are a table; a picture
//! copy is its handle bits, and the handle `0xDEAD` will not copy.

use super::support::{IconPayload, SAFELY_REMOVE, wide};
use crate::tray::{Change, LiveIconKey, ProcessStamp, Refusal, SenderPath, TrayFacts, TrayModel, TrayPicture};

const CHAT: ProcessStamp = ProcessStamp { id: 10, started: 100 };
const SYNC: ProcessStamp = ProcessStamp { id: 20, started: 200 };
/// Chat's process id, used again by another process after Chat ended.
const REBORN: ProcessStamp = ProcessStamp { id: 10, started: 900 };
const CHAT_WINDOW: u32 = 0x100;
const SYNC_WINDOW: u32 = 0x200;
const CHAT_PROGRAM: &str = "C:\\Apps\\Chat.exe";
const SYNC_PROGRAM: &str = "C:\\Apps\\Sync.exe";

/// Which process owns each window, and which program each process runs.
struct Facts {
    windows: Vec<(u32, ProcessStamp)>,
    programs: Vec<(ProcessStamp, &'static str)>,
    /// The process of the window a message came with.
    sender: Option<u32>,
}

impl Facts {
    fn new() -> Facts {
        Facts {
            windows: vec![(CHAT_WINDOW, CHAT), (SYNC_WINDOW, SYNC)],
            programs: vec![(CHAT, CHAT_PROGRAM), (SYNC, SYNC_PROGRAM), (REBORN, SYNC_PROGRAM)],
            sender: None,
        }
    }

    fn close(&mut self, window: u32) {
        self.windows.retain(|(held, _)| *held != window);
    }
}

impl TrayFacts for Facts {
    fn owner_of(&self, window: u32) -> Option<ProcessStamp> {
        self.windows.iter().find(|(held, _)| *held == window).map(|(_, stamp)| *stamp)
    }

    fn runs_program(&self, process: ProcessStamp, program: &SenderPath) -> bool {
        self.programs.iter().any(|(stamp, path)| *stamp == process && path.eq_ignore_ascii_case(program.as_str()))
    }

    fn sender(&self) -> Option<u32> {
        self.sender
    }
}

fn copy(bits: u32) -> Option<u32> {
    (bits != 0xDEAD).then_some(bits)
}

fn send(model: &mut TrayModel<u32>, facts: &Facts, payload: IconPayload) -> Result<(), Refusal> {
    model.receive(&payload.bytes(), facts, &mut copy)
}

fn chat(command: u32) -> IconPayload {
    IconPayload { command, owner: CHAT_WINDOW, path: wide(CHAT_PROGRAM), ..IconPayload::default() }
}

fn sync_guid(command: u32, owner: u32, path: &str) -> IconPayload {
    IconPayload { command, owner, flags: 0x27, guid: SAFELY_REMOVE, path: wide(path), ..IconPayload::default() }
}

#[test]
fn an_icon_is_added_changed_and_deleted_by_its_own_process() {
    let (facts, mut model) = (Facts::new(), TrayModel::default());
    assert_eq!(send(&mut model, &facts, chat(0)), Ok(()));
    assert_eq!(model.take_change(), Some(Change::Structure));
    let icon = &model.icons()[0];
    assert_eq!((icon.key, icon.process, icon.callback), (LiveIconKey::Window { owner: CHAT_WINDOW, uid: 1 }, CHAT, Some(0x401)));
    assert_eq!(icon.picture, TrayPicture::Copied(0x1234_5678));
    let tip = IconPayload { flags: 0x4, tip: wide("Two unread"), ..chat(1) };
    assert_eq!(send(&mut model, &facts, tip), Ok(()));
    assert_eq!(model.icons()[0].tip[0].as_str(), "Two unread");
    assert_eq!(send(&mut model, &facts, IconPayload { flags: 0, ..chat(2) }), Ok(()));
    assert!(model.icons().is_empty());
    assert_eq!(model.take_change(), Some(Change::Structure));
}

#[test]
fn a_re_add_from_the_same_process_replaces_the_icon_in_place() {
    let (facts, mut model) = (Facts::new(), TrayModel::default());
    send(&mut model, &facts, chat(0)).expect("added");
    send(&mut model, &facts, IconPayload { owner: SYNC_WINDOW, path: wide(SYNC_PROGRAM), ..IconPayload::default() }).expect("added");
    let again = IconPayload { tip: wide("After restart"), ..chat(0) };
    assert_eq!(send(&mut model, &facts, again), Ok(()));
    assert_eq!(model.icons().len(), 2);
    assert_eq!(model.icons()[0].arrival, 0, "kept in place");
    assert_eq!(model.icons()[0].tip[0].as_str(), "After restart");
}

#[test]
fn a_change_or_delete_for_an_icon_not_held_is_refused_and_creates_nothing() {
    let (facts, mut model) = (Facts::new(), TrayModel::default());
    assert_eq!(send(&mut model, &facts, chat(1)), Err(Refusal::Unknown));
    assert_eq!(send(&mut model, &facts, chat(2)), Err(Refusal::Unknown));
    assert!(model.icons().is_empty());
    assert_eq!(model.take_change(), None);
    assert_eq!(model.take_tally().count(Refusal::Unknown), 2);
}

#[test]
fn a_guid_icon_is_bound_to_the_process_and_program_that_added_it() {
    let (facts, mut model) = (Facts::new(), TrayModel::default());
    assert_eq!(send(&mut model, &facts, sync_guid(0, SYNC_WINDOW, SYNC_PROGRAM)), Ok(()));
    let taken = sync_guid(0, CHAT_WINDOW, CHAT_PROGRAM);
    assert_eq!(send(&mut model, &facts, taken), Err(Refusal::Binding), "another live process may not take it");
    for command in [1, 2, 3, 4] {
        let other = sync_guid(command, CHAT_WINDOW, "");
        assert_eq!(send(&mut model, &facts, other), Err(Refusal::Binding), "command {command} from another process");
        let unnamed = sync_guid(command, 0, "");
        assert_eq!(send(&mut model, &facts, unnamed), Err(Refusal::Binding), "command {command} with no owner");
    }
    let balloon = IconPayload { flags: 0x30, info: wide("Fake"), ..sync_guid(1, CHAT_WINDOW, "") };
    assert_eq!(send(&mut model, &facts, balloon), Err(Refusal::Binding));
    assert!(model.icons()[0].balloon.is_none(), "no one else re-balloons it");
    let own = IconPayload { flags: 0x24, tip: wide("Synced"), ..sync_guid(1, SYNC_WINDOW, "") };
    assert_eq!(send(&mut model, &facts, own), Ok(()));
    assert_eq!(model.icons()[0].tip[0].as_str(), "Synced");
    assert_eq!(send(&mut model, &facts, sync_guid(2, SYNC_WINDOW, "")), Ok(()));
    assert!(model.icons().is_empty());
}

#[test]
fn a_guid_add_must_name_the_program_its_owner_runs() {
    let (facts, mut model) = (Facts::new(), TrayModel::default());
    let no_path = sync_guid(0, SYNC_WINDOW, "");
    assert_eq!(send(&mut model, &facts, no_path), Err(Refusal::Binding));
    let wrong = sync_guid(0, SYNC_WINDOW, CHAT_PROGRAM);
    assert_eq!(send(&mut model, &facts, wrong), Err(Refusal::Program));
    let posing = IconPayload { path: wide(SYNC_PROGRAM), ..chat(0) };
    assert_eq!(send(&mut model, &facts, posing), Err(Refusal::Program), "an owner window in another program");
    assert!(model.icons().is_empty());
}

#[test]
fn a_guid_left_by_a_process_that_ended_goes_to_the_next_that_adds_it() {
    let (mut facts, mut model) = (Facts::new(), TrayModel::default());
    send(&mut model, &facts, sync_guid(0, SYNC_WINDOW, SYNC_PROGRAM)).expect("added");
    facts.close(SYNC_WINDOW);
    facts.windows.push((0x300, REBORN));
    assert_eq!(send(&mut model, &facts, sync_guid(0, 0x300, SYNC_PROGRAM)), Ok(()));
    assert_eq!((model.icons().len(), model.icons()[0].process), (1, REBORN));
}

#[test]
fn a_window_handle_used_again_by_another_process_names_a_ghost() {
    let (mut facts, mut model) = (Facts::new(), TrayModel::default());
    send(&mut model, &facts, chat(0)).expect("added");
    model.take_change();
    facts.windows = vec![(CHAT_WINDOW, REBORN), (SYNC_WINDOW, SYNC)];
    let modify = IconPayload { flags: 0x4, path: Vec::new(), ..chat(1) };
    assert_eq!(send(&mut model, &facts, modify), Err(Refusal::Unknown), "a click never reaches a recycled window");
    assert!(model.icons().is_empty(), "the ghost went");
    assert_eq!(model.take_change(), Some(Change::Structure));
}

#[test]
fn ghosts_go_when_the_tray_looks_and_on_a_message_from_their_process() {
    let (mut facts, mut model) = (Facts::new(), TrayModel::default());
    send(&mut model, &facts, chat(0)).expect("added");
    send(&mut model, &facts, IconPayload { uid: 2, ..chat(0) }).expect("added");
    send(&mut model, &facts, IconPayload { owner: SYNC_WINDOW, path: wide(SYNC_PROGRAM), ..IconPayload::default() }).expect("added");
    model.take_change();
    facts.close(SYNC_WINDOW);
    assert!(!model.prune(&Facts::new()), "nothing is gone while every window lives");
    assert!(model.prune(&facts));
    assert_eq!(model.icons().len(), 2);
    assert_eq!(model.take_change(), Some(Change::Structure));
    facts.windows.push((0x101, CHAT));
    send(&mut model, &facts, IconPayload { owner: 0x101, uid: 5, ..chat(0) }).expect("added");
    facts.close(CHAT_WINDOW);
    send(&mut model, &facts, IconPayload { owner: 0x101, uid: 6, ..chat(0) }).expect("added");
    let left: Vec<u32> = model.icons().iter().map(|icon| icon.uid).collect();
    assert_eq!(left, [5, 6], "a message from Chat's process took its dead window's icons");
}

#[test]
fn one_process_holds_sixteen_icons_and_the_tray_a_hundred_and_twenty_eight() {
    let (mut facts, mut model) = (Facts::new(), TrayModel::default());
    for uid in 0..16 {
        assert_eq!(send(&mut model, &facts, IconPayload { uid, ..chat(0) }), Ok(()), "icon {uid}");
    }
    assert_eq!(send(&mut model, &facts, IconPayload { uid: 16, ..chat(0) }), Err(Refusal::Flood));
    assert_eq!(send(&mut model, &facts, IconPayload { uid: 3, tip: wide("again"), ..chat(0) }), Ok(()), "a re-add is no new icon");
    for process in 0..8u32 {
        let stamp = ProcessStamp { id: 1000 + process, started: 1 };
        facts.windows.push((0x1000 + process, stamp));
        facts.programs.push((stamp, CHAT_PROGRAM));
        for uid in 0..16 {
            let _ = send(&mut model, &facts, IconPayload { owner: 0x1000 + process, uid, ..chat(0) });
        }
    }
    assert_eq!(model.icons().len(), 128);
    assert_eq!(send(&mut model, &facts, IconPayload { owner: SYNC_WINDOW, path: wide(SYNC_PROGRAM), ..IconPayload::default() }), Err(Refusal::Flood));
    assert!(model.take_tally().count(Refusal::Flood) >= 2);
}

#[test]
fn eight_balloons_are_kept_the_oldest_going_first_and_an_empty_one_clears() {
    let (facts, mut model) = (Facts::new(), TrayModel::default());
    for uid in 0..9 {
        send(&mut model, &facts, IconPayload { uid, ..chat(0) }).expect("added");
        let balloon = IconPayload { uid, flags: 0x10, info: wide("Done"), info_title: wide("Copy"), ..chat(1) };
        send(&mut model, &facts, balloon).expect("ballooned");
    }
    let with: Vec<u32> = model.icons().iter().filter(|icon| icon.balloon.is_some()).map(|icon| icon.uid).collect();
    assert_eq!(with, (1..9).collect::<Vec<u32>>());
    let note = model.icons()[8].balloon.clone().expect("a balloon");
    assert_eq!((note.title.as_str(), note.text.as_str()), ("Copy", "Done"));
    send(&mut model, &facts, IconPayload { uid: 8, flags: 0x10, info: Vec::new(), ..chat(1) }).expect("cleared");
    assert!(model.icons()[8].balloon.is_none());
}

#[test]
fn the_hidden_state_follows_its_mask_and_a_picture_change_is_only_a_picture() {
    let (facts, mut model) = (Facts::new(), TrayModel::default());
    send(&mut model, &facts, chat(0)).expect("added");
    model.take_change();
    send(&mut model, &facts, IconPayload { flags: 0x8, state: 1, state_mask: 0, ..chat(1) }).expect("no mask");
    assert!(!model.icons()[0].hidden);
    assert_eq!(model.take_change(), None);
    send(&mut model, &facts, IconPayload { flags: 0x8, state: 1, state_mask: 1, ..chat(1) }).expect("hidden");
    assert!(model.icons()[0].hidden);
    assert_eq!(model.take_change(), Some(Change::Structure));
    let serial = model.icons()[0].picture_serial;
    send(&mut model, &facts, IconPayload { flags: 0x2, icon: 0x4444, ..chat(1) }).expect("a new picture");
    assert_eq!(model.take_change(), Some(Change::Picture));
    assert!(model.icons()[0].picture_serial > serial);
    send(&mut model, &facts, IconPayload { flags: 0x2, icon: 0xDEAD, ..chat(1) }).expect("taken, unreadable");
    assert_eq!(model.icons()[0].picture, TrayPicture::Unavailable);
    send(&mut model, &facts, IconPayload { flags: 0x2, icon: 0, ..chat(1) }).expect("no picture");
    assert_eq!(model.icons()[0].picture, TrayPicture::Unavailable);
}

#[test]
fn the_same_picture_sent_again_is_a_new_picture() {
    let (facts, mut model) = (Facts::new(), TrayModel::default());
    let same = |command| IconPayload { flags: 0x2, icon: 0x4444, ..chat(command) };
    send(&mut model, &facts, same(0)).expect("added");
    let first = model.icons()[0].picture_serial;
    send(&mut model, &facts, same(1)).expect("the same handle again");
    assert!(model.icons()[0].picture_serial > first, "a new serial, so a new decode");
}

#[test]
fn a_refused_message_never_copies_a_picture() {
    let (facts, mut model) = (Facts::new(), TrayModel::<u32>::default());
    let mut copies = 0;
    let mut counting = |bits: u32| {
        copies += 1;
        Some(bits)
    };
    let stranger = IconPayload { owner: 0x999, ..chat(0) };
    assert_eq!(model.receive(&stranger.bytes(), &facts, &mut counting), Err(Refusal::Owner));
    assert_eq!(model.receive(&chat(1).bytes(), &facts, &mut counting), Err(Refusal::Unknown));
    assert_eq!(copies, 0);
}

#[test]
fn the_version_and_the_focus_are_the_icon_s_own() {
    let (facts, mut model) = (Facts::new(), TrayModel::default());
    send(&mut model, &facts, chat(0)).expect("added");
    model.take_change();
    send(&mut model, &facts, IconPayload { flags: 0, timeout_or_version: 4, path: Vec::new(), ..chat(4) }).expect("version");
    assert_eq!(model.icons()[0].version, 4);
    assert_eq!(model.take_change(), Some(Change::Structure));
    send(&mut model, &facts, IconPayload { flags: 0, timeout_or_version: 4, path: Vec::new(), ..chat(4) }).expect("same");
    assert_eq!(model.take_change(), None, "the same version changes nothing");
    let before = model.icons()[0].focus_asked;
    send(&mut model, &facts, IconPayload { flags: 0, path: Vec::new(), ..chat(3) }).expect("focus");
    assert!(model.icons()[0].focus_asked > before);
}

#[test]
fn a_rect_request_finds_its_icon_by_key() {
    let (facts, mut model) = (Facts::new(), TrayModel::default());
    send(&mut model, &facts, sync_guid(0, SYNC_WINDOW, SYNC_PROGRAM)).expect("added");
    let guid = u128::from_le_bytes(SAFELY_REMOVE);
    assert!(model.find(0, 0, Some(guid)).is_some());
    assert!(model.find(SYNC_WINDOW, 1, None).is_none(), "a GUID icon is named by its GUID");
}

#[test]
fn a_message_that_comes_with_another_process_s_window_is_refused() {
    let (mut facts, mut model) = (Facts::new(), TrayModel::default());
    facts.sender = Some(SYNC.id);
    assert_eq!(send(&mut model, &facts, chat(0)), Err(Refusal::Sender), "Sync's window, Chat's icon");
    facts.sender = Some(CHAT.id);
    assert_eq!(send(&mut model, &facts, chat(0)), Ok(()));
    facts.sender = Some(SYNC.id);
    assert_eq!(send(&mut model, &facts, chat(2)), Err(Refusal::Sender), "nor may it delete Chat's");
    assert_eq!(model.icons().len(), 1);
}
