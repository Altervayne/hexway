//! What a drag off the shelf carries and answers, with no drag run: a real
//! data object of a scratch file, and the source's callbacks called directly.

// -- Std Imports --
use std::time::{Duration, Instant};

// -- Windows Imports --
use windows::Win32::Foundation::{DRAGDROP_S_CANCEL, DRAGDROP_S_DROP, DRAGDROP_S_USEDEFAULTCURSORS, S_OK};
use windows::Win32::System::Com::IDataObject;
use windows::Win32::System::DataExchange::RegisterClipboardFormatW;
use windows::Win32::System::Ole::{CF_HDROP, DROPEFFECT_COPY, DROPEFFECT_LINK, DROPEFFECT_MOVE, IDropSource, ReleaseStgMedium};
use windows::Win32::System::SystemServices::{MK_CONTROL, MK_LBUTTON, MK_MBUTTON, MK_RBUTTON, MK_SHIFT, MODIFIERKEYS_FLAGS};
use windows::Win32::UI::Shell::CFSTR_PREFERREDDROPEFFECT;
use windows::Win32::UI::WindowsAndMessaging::{DispatchMessageW, MSG, PM_REMOVE, PeekMessageW};

// -- Crate Imports --
use super::{DragSource, DragStop, ENDED_BY_ESCAPE, EscapeWatch, file_data, file_id_list, offered, was_pressed};
use crate::config::scratch::ScratchDirectory;
use crate::hexboard::drop_files;
use crate::platform::OleSession;
use crate::platform::file_drag::{block_bytes, drag_distance, in_memory};

fn bytes_of(data: &IDataObject, format: u16) -> Vec<u8> {
    // SAFETY: the medium is a block of memory, as asked, released once.
    unsafe {
        let mut medium = data.GetData(&in_memory(format)).expect("the format");
        let bytes = block_bytes(medium.u.hGlobal).expect("its bytes");
        ReleaseStgMedium(&mut medium);
        bytes
    }
}

#[test]
fn a_file_and_a_folder_are_carried_as_themselves_with_copy_preferred_and_nothing_touches_them() {
    let _ole = OleSession::enter();
    let folder = ScratchDirectory::new("shelf-drag");
    let file = folder.path.join("caf\u{E9} plan.txt");
    std::fs::write(&file, b"kept").expect("a scratch file");
    for path in [file.as_path(), folder.path.as_path()] {
        let data = file_data(&file_id_list(path).expect("its list")).expect("its data");
        let listed = drop_files::parse(&bytes_of(&data, CF_HDROP.0)).expect("a list of files");
        assert_eq!(listed.iter().map(|path| String::from_utf16_lossy(path)).collect::<Vec<_>>(), [path.to_string_lossy()]);
        // SAFETY: registers a format by a constant name.
        let preferred = unsafe { RegisterClipboardFormatW(CFSTR_PREFERREDDROPEFFECT) } as u16;
        assert_eq!(bytes_of(&data, preferred)[..4], DROPEFFECT_COPY.0.to_le_bytes());
    }
    assert_eq!(std::fs::read(&file).expect("still there"), b"kept");
}

#[test]
fn a_file_that_is_gone_has_no_list_and_so_no_drag() {
    let _ole = OleSession::enter();
    let folder = ScratchDirectory::new("shelf-drag-gone");
    assert!(file_id_list(&folder.path.join("gone.txt")).is_err());
}

#[test]
fn move_is_offered_only_with_shift_down_as_the_drag_starts() {
    assert_eq!(offered(false).0, DROPEFFECT_COPY.0 | DROPEFFECT_LINK.0);
    assert_eq!(offered(true).0, DROPEFFECT_COPY.0 | DROPEFFECT_LINK.0 | DROPEFFECT_MOVE.0);
    let code = include_str!("../outgoing.rs");
    let at = |text: &str| code.find(text).unwrap_or_else(|| panic!("{text}"));
    assert!(at("offered(shift_is_down())") < at("SHDoDragDrop(None, &data, &source, effects)"));
}

#[test]
fn the_button_drops_escape_a_second_button_and_a_stop_cancel() {
    let stop = DragStop::default();
    let source: IDropSource = DragSource { stop: stop.clone(), escape_key: || false }.into();
    let asked = |escape: bool, keys: MODIFIERKEYS_FLAGS| {
        // SAFETY: a call by value.
        unsafe { source.QueryContinueDrag(escape, keys) }
    };
    let with = |other: MODIFIERKEYS_FLAGS| MODIFIERKEYS_FLAGS(MK_LBUTTON.0 | other.0);
    for keys in [MK_LBUTTON, with(MK_SHIFT), with(MK_CONTROL)] {
        assert_eq!((asked(false, keys), asked(true, keys)), (S_OK, DRAGDROP_S_CANCEL));
    }
    assert_eq!([with(MK_RBUTTON), with(MK_MBUTTON), MK_RBUTTON].map(|keys| asked(false, keys)), [DRAGDROP_S_CANCEL; 3]);
    assert_eq!(asked(false, MODIFIERKEYS_FLAGS(0)), DRAGDROP_S_DROP);
    // SAFETY: a call by value.
    assert_eq!(unsafe { source.GiveFeedback(DROPEFFECT_COPY) }, DRAGDROP_S_USEDEFAULTCURSORS);
    stop.ask();
    assert_eq!((asked(false, MK_LBUTTON), asked(false, MODIFIERKEYS_FLAGS(0))), (DRAGDROP_S_CANCEL, DRAGDROP_S_CANCEL), "even as the button comes up");
}

#[test]
fn escape_that_another_window_got_cancels_and_never_drops() {
    let source: IDropSource = DragSource { stop: DragStop::default(), escape_key: || true }.into();
    for keys in [MK_LBUTTON, MODIFIERKEYS_FLAGS(0)] {
        // SAFETY: a call by value.
        assert_eq!(unsafe { source.QueryContinueDrag(false, keys) }, DRAGDROP_S_CANCEL, "even as the button comes up");
    }
    assert!(was_pressed(i16::MIN) && was_pressed(1) && was_pressed(i16::MIN | 1) && !was_pressed(0), "held, or down and up between two looks");
}

/// Dispatch this thread's messages until `done`, for a second at most.
fn dispatch_until(done: impl Fn() -> bool) {
    let begun = Instant::now();
    while !done() && begun.elapsed() < Duration::from_secs(1) {
        let mut message = MSG::default();
        // SAFETY: the message is a live local of this thread.
        while unsafe { PeekMessageW(&mut message, None, 0, 0, PM_REMOVE) }.as_bool() {
            // SAFETY: as filled by the call above.
            unsafe { DispatchMessageW(&message) };
        }
        std::thread::sleep(Duration::from_millis(1));
    }
}

#[test]
fn escape_is_looked_for_while_a_drag_runs_and_no_longer() {
    let stop = DragStop::default();
    let watch = EscapeWatch::begin(&stop, || true);
    dispatch_until(|| stop.asked());
    assert!(stop.asked(), "with no move of the pointer");
    drop(watch);
    assert!(ENDED_BY_ESCAPE.with_borrow(Option::is_none));
    let stop = DragStop::default();
    let watch = EscapeWatch::begin(&stop, || false);
    let until = Instant::now() + Duration::from_millis(60);
    dispatch_until(|| Instant::now() > until);
    assert!(!stop.asked());
    drop(watch);
    let code = include_str!("../outgoing.rs");
    let at = |text: &str| code.find(text).unwrap_or_else(|| panic!("{text}"));
    assert!(at("        escape_pressed();\n") < at("EscapeWatch::begin(stop, escape_pressed)"), "an older press is forgotten first");
}

#[test]
fn the_drag_distance_is_the_system_s() {
    let (across, down) = drag_distance(96);
    assert!(across >= 1 && down >= 1);
}

/// Neither side of a drag has a call that deletes, moves or renames, reads
/// what a drop did, or reports one.
#[test]
fn nothing_here_can_delete_or_move_a_file() {
    let code = |source: &'static str| source.split("// # Tests #").next().expect("the code");
    let sources = [
        code(include_str!("../mod.rs")),
        code(include_str!("../incoming.rs")),
        code(include_str!("../outgoing.rs")),
        include_str!("../incoming/silence.rs"),
        include_str!("../../../app/state/shelf/dragging.rs"),
        include_str!("../../../app/state/shelf/receiving.rs"),
    ];
    for source in sources {
        for call in ["remove_file", "remove_dir", "DeleteFile", "MoveFile", "SHFileOperation", "IFileOperation", "std::fs", "PERFORMEDDROPEFFECT", "InvokeCommand"] {
            assert!(!source.contains(call), "{call}");
        }
    }
    assert!(!sources[1].contains("DROPEFFECT_MOVE"), "the target has no word for a move");
    assert!(!sources[2].contains("Ok(effect)"));
}
