//! Items put back on the clipboard, over the fake one: what is written and in
//! what order, what a refusal leaves behind, and what another's name says.

// -- Std Imports --
use std::sync::Arc;
use std::sync::atomic::Ordering;
use std::time::{Duration, Instant};

// -- Crate Imports --
use super::fake_clipboard::{Call, FakeClipboard};
use super::loop_script::{
    HELD, NOTEPAD, VAULT, Watched, asked, changed, excluding, failed, keeping_all, order, ordering, quiet, text_order, texts, watch,
    watch_one, written,
};
use super::source::{ClipboardFormat, Marker};
use super::watch_loop::{OPEN_PAUSES, Woken};
use super::write::Part;
use super::{ClipboardWatch, Shared, WriteAnswer, WriteFailure, WriteOrder};

/// `order` written over a clipboard that holds a text already looked at.
fn write_over(clipboard: &FakeClipboard, order: WriteOrder) -> Watched {
    clipboard.sequence.set(1);
    watch(&ordering(order), clipboard, vec![asked(), changed(), quiet()])
}

/// The same while no try opens the clipboard: each wait is one of its pauses.
fn write_over_held(clipboard: &FakeClipboard) -> Watched {
    clipboard.sequence.set(1);
    let pauses = OPEN_PAUSES.map(|_| quiet());
    watch(&ordering(text_order(1)), clipboard, std::iter::once(asked()).chain(pauses).collect())
}

#[test]
fn an_item_goes_with_its_marks_first_every_format_ended_and_is_no_new_copy() {
    let clipboard = FakeClipboard::with_text("held");
    let item = order(
        1,
        &[
            (ClipboardFormat::Png, b"png"),
            (ClipboardFormat::DibV5, b"v5"),
            (ClipboardFormat::Dib, b"dib"),
            (ClipboardFormat::Rtf, b"rtf"),
            (ClipboardFormat::Html, b"html"),
            (ClipboardFormat::Text, b"a\0"),
        ],
    );
    let watched = write_over(&clipboard, item);
    assert_eq!(watched.written, [WriteAnswer { serial: 1, item: 91, result: Ok(clipboard.sequence.get()) }]);
    assert_eq!((watched.captures.len(), watched.dropped, watched.wakes), (0, 0, 1));
    let made = clipboard.made.borrow().clone();
    let content = |format, bytes: &[u8]| (Part::Content(format), bytes.to_vec());
    assert_eq!(
        made,
        [
            (Part::KeepLocal, vec![0; 4]),
            (Part::KeepOutOfHistory, vec![0; 4]),
            (Part::Origin, 91u64.to_le_bytes().to_vec()),
            content(ClipboardFormat::Png, b"png"),
            content(ClipboardFormat::DibV5, b"v5"),
            content(ClipboardFormat::Dib, b"dib"),
            content(ClipboardFormat::Rtf, b"rtf\0"),
            content(ClipboardFormat::Html, b"html\0"),
            content(ClipboardFormat::Text, b"a\0\0\0"),
        ]
    );
    let puts = made.iter().map(|(part, _)| Call::Put(*part));
    assert_eq!(clipboard.calls(), [Call::Open, Call::Empty].into_iter().chain(puts).chain([Call::Close]).collect::<Vec<_>>());
}

#[test]
fn a_plain_text_writes_the_text_and_the_marks_alone_and_files_go_as_a_copy() {
    let parts = |order| {
        let clipboard = FakeClipboard::with_text("held");
        assert_eq!(written(&write_over(&clipboard, order)), [1]);
        clipboard.made.take().split_off(3)
    };
    assert_eq!(parts(text_order(1)), [(Part::Content(ClipboardFormat::Text), b"a\0\0\0".to_vec())]);
    assert_eq!(
        parts(order(1, &[(ClipboardFormat::Files, b"list")])),
        [(Part::CopyEffect, vec![1, 0, 0, 0]), (Part::Content(ClipboardFormat::Files), b"list".to_vec())]
    );
}

#[test]
fn a_clipboard_that_never_comes_free_is_left_as_it_was() {
    let clipboard = FakeClipboard::with_text("held");
    *clipboard.refusals.borrow_mut() = vec![HELD; 6];
    let watched = write_over_held(&clipboard);
    assert_eq!(watched.written, failed(1, WriteFailure::Busy));
    assert_eq!(clipboard.calls(), [Call::Open; 6]);
    let pauses: Vec<Duration> = watched.limits.iter().flatten().copied().take(5).collect();
    assert_eq!(pauses, OPEN_PAUSES);

    let hung = FakeClipboard::with_text("held");
    hung.hung.set(true);
    assert_eq!(write_over_held(&hung).written, failed(1, WriteFailure::Busy));
    assert!(hung.calls().is_empty(), "its owner would hold the emptying");
}

#[test]
fn what_fails_before_the_emptying_leaves_the_clipboard_and_after_it_leaves_nothing() {
    let clipboard = FakeClipboard::with_text("held");
    clipboard.no_memory.set(Some(8));
    assert_eq!(write_over(&clipboard, text_order(1)).written, failed(1, WriteFailure::Refused(8)));
    assert!(clipboard.calls().is_empty(), "never opened");

    let clipboard = FakeClipboard::with_text("held");
    clipboard.not_emptied.set(Some(6));
    assert_eq!(write_over(&clipboard, text_order(1)).written, failed(1, WriteFailure::Refused(6)));
    assert_eq!(clipboard.calls(), [Call::Open, Call::Empty, Call::Close]);

    for puts in 0..4 {
        let clipboard = FakeClipboard::with_text("held");
        clipboard.not_put.set(Some((puts, 8)));
        let watched = write_over(&clipboard, text_order(1));
        assert_eq!(watched.written, failed(1, WriteFailure::Emptied(8)));
        assert_eq!(watched.captures.len(), 0);
        let calls = clipboard.calls();
        let emptied = calls.iter().rposition(|call| *call == Call::Empty).unwrap();
        assert_eq!(emptied, puts + 2, "emptied again once {puts} parts were put");
        assert!(!calls[emptied..].iter().any(|call| matches!(call, Call::Put(_))));
    }
}

#[test]
fn an_order_past_its_time_or_met_by_the_stop_touches_nothing() {
    let clipboard = FakeClipboard::with_text("held");
    let late = WriteOrder { until: Instant::now(), ..text_order(1) };
    assert_eq!(write_over(&clipboard, late).written, failed(1, WriteFailure::Late));
    assert!(clipboard.calls().is_empty());

    let clipboard = FakeClipboard::with_text("held");
    clipboard.sequence.set(1);
    clipboard.refusals.borrow_mut().push(HELD);
    let shared = ordering(text_order(1));
    let stops = || shared.stopping.store(true, Ordering::SeqCst);
    let watched = watch(&shared, &clipboard, vec![asked(), (Woken::TimedOut, Box::new(stops))]);
    assert_eq!(watched.written, failed(1, WriteFailure::Late));
    assert_eq!(clipboard.calls(), [Call::Open], "never emptied");
}

#[test]
fn a_copy_that_only_names_an_item_is_read_as_any_other() {
    for (name, back) in [(Some(7), Some(7)), (None, None)] {
        let clipboard = FakeClipboard::with_text("b");
        clipboard.copy_anew();
        clipboard.item.set(Some(name));
        let watched = watch(&Shared::with_rules(keeping_all()), &clipboard, vec![changed(), quiet()]);
        assert_eq!((texts(&watched), watched.captures[0].written_back), (vec![&b"b\0"[..]], back));
    }
}

#[test]
fn an_item_another_hexway_put_back_is_named_and_none_of_it_is_read() {
    let marked = || FakeClipboard::with_text("b").marked(Marker::HistoryAllowed, Some(0));
    let clipboard = marked();
    clipboard.own(1, NOTEPAD);
    let shared = Shared::with_rules(excluding());
    clipboard.copy_anew();
    clipboard.item.set(Some(Some(7)));
    let watched = watch(&shared, &clipboard, vec![changed(), quiet()]);
    assert_eq!(watched.captures.len(), 1);
    assert_eq!((watched.captures[0].written_back, watched.captures[0].formats.len()), (Some(7), 0));
    assert_eq!(clipboard.calls(), [Call::Open, Call::MarkerValue(Marker::HistoryAllowed), Call::Close]);

    // A name that does not read leaves it out, and an excluded program's
    // rules hold for it too.
    let unread = marked();
    unread.copy_anew();
    unread.item.set(Some(None));
    assert!(watch(&shared, &unread, vec![changed(), quiet()]).captures.is_empty());
    let excluded = marked();
    excluded.own(1, VAULT);
    excluded.copy_anew();
    excluded.item.set(Some(Some(7)));
    assert!(watch(&shared, &excluded, vec![changed(), quiet()]).captures.is_empty());
    assert!(watch_one(keeping_all(), &marked()).captures.is_empty(), "the marks alone still count");
}

#[test]
fn the_newest_order_replaces_one_still_waiting_and_a_stop_lets_it_go() {
    let shared = Shared::with_rules(keeping_all());
    let watch = ClipboardWatch { shared: Arc::clone(&shared), thread: None };
    watch.write(text_order(1));
    watch.write(text_order(2));
    assert!(shared.write_waits());
    assert_eq!(shared.write.lock().unwrap().as_ref().map(|order| order.serial), Some(2));
    watch.signal_stop();
    assert!(!shared.write_waits() && watch.take_written().is_empty());
}
