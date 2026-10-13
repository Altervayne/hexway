//! A direct appbar exchange on hands that only record: the section is made
//! for Explorer's process, the copy names that process and carries the
//! handle whole, the rectangle is read through Explorer's process after the
//! answer, and the section is freed through it whatever happens.

use crate::tray::wire::word_at;
use crate::tray::{APPBAR_COPY_SIZE, APPBAR_DATA_SIZE, AppbarData, ExchangeHands, Exchanged, exchange};

/// Explorer's process and a section handle past 32 bits.
const EXPLORER: u32 = 5120;
const HANDLE: u64 = 0x0000_01EF_B384_9B00;

#[derive(Default)]
struct Recorder {
    steps: Vec<String>,
    copy: Option<[u8; APPBAR_COPY_SIZE]>,
    answer: Option<usize>,
    /// The bottom the tray leaves in the section.
    granted_bottom: i32,
    no_section: bool,
}

impl ExchangeHands for Recorder {
    fn make_section(&mut self, bytes: &[u8; APPBAR_DATA_SIZE], process: u32) -> Option<u64> {
        self.steps.push(format!("make for {process}"));
        assert_eq!(word_at(bytes, 0), Some(40));
        (!self.no_section).then_some(HANDLE)
    }
    fn read_section(&mut self, handle: u64, process: u32) -> Option<[u8; APPBAR_DATA_SIZE]> {
        self.steps.push(format!("read {handle:#x} from {process}"));
        let mut bytes = bar().bytes();
        bytes[28..32].copy_from_slice(&self.granted_bottom.to_le_bytes());
        Some(bytes)
    }
    fn free_section(&mut self, handle: u64, process: u32) {
        self.steps.push(format!("free {handle:#x} from {process}"));
    }
    fn send(&mut self, copy: &[u8; APPBAR_COPY_SIZE]) -> Option<usize> {
        self.steps.push("send".to_owned());
        self.copy = Some(*copy);
        self.answer
    }
}

fn bar() -> AppbarData {
    AppbarData { window: 0x0004_0A2C, callback: 0xC0DE, edge: 3, rect: (0, 733, 1520, 823), lparam: 0 }
}

fn wide_word(bytes: &[u8], offset: usize) -> u64 {
    u64::from_le_bytes(bytes[offset..offset + 8].try_into().expect("eight bytes"))
}

#[test]
fn the_section_is_made_for_explorers_process_and_read_and_freed_through_it() {
    let mut hands = Recorder { answer: Some(1), granted_bottom: 775, ..Recorder::default() };
    let exchanged = exchange(&mut hands, &bar(), 2, true, EXPLORER);
    assert_eq!(exchanged, Some(Exchanged { answer: 1, rect: Some((0, 733, 1520, 775)) }));
    assert_eq!(hands.steps, ["make for 5120", "send", "read 0x1efb3849b00 from 5120", "free 0x1efb3849b00 from 5120"]);
    let copy = hands.copy.expect("sent");
    assert_eq!(wide_word(&copy, 48), HANDLE, "the handle whole");
    assert_eq!(word_at(&copy, 56), Some(EXPLORER), "the process it is valid in");
}

#[test]
fn a_section_is_freed_even_when_no_answer_came() {
    let mut hands = Recorder::default();
    assert_eq!(exchange(&mut hands, &bar(), 3, true, EXPLORER), None);
    assert_eq!(hands.steps, ["make for 5120", "send", "free 0x1efb3849b00 from 5120"], "nothing read, still freed");
}

#[test]
fn a_message_that_brings_nothing_back_has_no_section_and_still_names_explorer() {
    let mut hands = Recorder { answer: Some(1), ..Recorder::default() };
    assert_eq!(exchange(&mut hands, &bar(), 0, false, EXPLORER), Some(Exchanged { answer: 1, rect: None }));
    assert_eq!(hands.steps, ["send"]);
    let copy = hands.copy.expect("sent");
    assert_eq!((wide_word(&copy, 48), word_at(&copy, 56)), (0, Some(EXPLORER)));
}

#[test]
fn no_section_means_nothing_is_sent() {
    let mut hands = Recorder { answer: Some(1), no_section: true, ..Recorder::default() };
    assert_eq!(exchange(&mut hands, &bar(), 3, true, EXPLORER), None);
    assert_eq!(hands.steps, ["make for 5120"]);
}
