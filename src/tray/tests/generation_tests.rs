//! Serials across tray threads: each thread's model starts past every serial
//! an earlier one could mint, so a picture's key never names an older
//! thread's picture the render device still holds.

use super::support::{IconPayload, wide};
use crate::tray::{ProcessStamp, SenderPath, TrayFacts, TrayModel};
use crate::ui::tray_picture_key;

const WINDOW: u32 = 0x100;

/// One window of one process that runs every program.
struct OneWindow;

impl TrayFacts for OneWindow {
    fn owner_of(&self, window: u32) -> Option<ProcessStamp> {
        (window == WINDOW).then_some(ProcessStamp { id: 10, started: 100 })
    }

    fn runs_program(&self, _process: ProcessStamp, _program: &SenderPath) -> bool {
        true
    }

    fn sender(&self) -> Option<u32> {
        None
    }
}

/// The picture serial and the balloon serial the first icon added to the
/// model of `generation` gets, with a picture and a balloon.
fn first_serials(generation: u64) -> (u64, u64) {
    let mut model = TrayModel::of_generation(generation);
    let added = IconPayload {
        command: 0,
        owner: WINDOW,
        flags: 0x2 | 0x10,
        icon: 0x4444,
        info: wide("Done"),
        path: wide("C:\\Apps\\Chat.exe"),
        ..IconPayload::default()
    };
    model.receive(&added.bytes(), &OneWindow, &mut |bits| Some(bits)).expect("added");
    let icon = &model.icons()[0];
    (icon.picture_serial, icon.balloon.as_ref().expect("a balloon").serial)
}

#[test]
fn two_tray_threads_never_give_one_picture_key_or_one_balloon_serial() {
    let ((first_picture, first_balloon), (second_picture, second_balloon)) = (first_serials(1), first_serials(2));
    assert!(second_picture - first_picture >= 1 << 40, "a later thread starts past every serial the last could mint");
    assert_ne!(tray_picture_key(first_picture, 16, 0xE8E6E2), tray_picture_key(second_picture, 16, 0xE8E6E2));
    assert!(second_balloon - first_balloon >= 1 << 40, "a balloon from a later thread is newer than any seen");
}
