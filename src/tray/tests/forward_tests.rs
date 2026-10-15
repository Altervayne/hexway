//! Pass-through: the app hears Hexway's reply before anything is forwarded,
//! icon messages travel as notices in order, appbar messages as requests
//! ahead of them, rect requests stay local, the queue is bounded, and giving
//! the role back drains it and knows whether forwarding was ever incomplete.

use super::support::{IconPayload, rect_payload, wide};
use crate::tray::{
    DRAIN_WAIT, ForwardQueue, LiveIconKey, NOTICE_TIMEOUT, PayloadKind, ProcessStamp, Pushed, RectBook, REQUEST_TIMEOUT,
    REQUEST_WAIT, Routing, SenderPath, TrayFacts, TrayModel, payload_kind, routing, take_payload,
};

struct OneApp;

impl TrayFacts for OneApp {
    fn owner_of(&self, window: u32) -> Option<ProcessStamp> {
        (window == 0x100).then_some(ProcessStamp { id: 10, started: 1 })
    }

    fn runs_program(&self, _: ProcessStamp, _: &SenderPath) -> bool {
        true
    }
}

fn add() -> IconPayload {
    IconPayload { owner: 0x100, path: wide("C:\\Apps\\Chat.exe"), ..IconPayload::default() }
}

#[test]
fn every_payload_travels_its_own_way() {
    assert_eq!(routing(payload_kind(1)), Routing::Notice);
    assert_eq!(routing(payload_kind(0)), Routing::Request);
    assert_eq!(routing(payload_kind(3)), Routing::Local);
    assert_eq!(routing(payload_kind(2)), Routing::Notice, "an unknown payload is passed on as Explorer would have had it");
}

#[test]
fn an_icon_message_is_answered_by_the_model_before_anything_is_forwarded() {
    let mut model = TrayModel::<u32>::default();
    let book = RectBook::default();
    let mut copy = |bits: u32| Some(bits);
    let taken = take_payload(Some(PayloadKind::Icon), &add().bytes(), (&mut model, &book), &OneApp, &mut copy);
    assert_eq!((taken.reply, taken.routing), (Some(1), Routing::Notice));
    assert_eq!(model.icons().len(), 1);
    let refused = IconPayload { owner: 0x999, ..add() };
    let taken = take_payload(Some(PayloadKind::Icon), &refused.bytes(), (&mut model, &book), &OneApp, &mut copy);
    assert_eq!((taken.reply, taken.routing), (Some(0), Routing::Notice), "refused, and still passed on unchanged");
    let appbar = take_payload(Some(PayloadKind::Appbar), &[0; 48], (&mut model, &book), &OneApp, &mut copy);
    assert_eq!((appbar.reply, appbar.routing), (None, Routing::Request), "an appbar message's answer is Explorer's");
    let unknown = take_payload(None, &[0; 8], (&mut model, &book), &OneApp, &mut copy);
    assert_eq!(unknown.reply, Some(0));
}

#[test]
fn a_rect_request_is_answered_from_the_bar_and_never_forwarded() {
    let mut model = TrayModel::<u32>::default();
    let mut copy = |bits: u32| Some(bits);
    let empty = RectBook::default();
    take_payload(Some(PayloadKind::Icon), &add().bytes(), (&mut model, &empty), &OneApp, &mut copy);
    let key = LiveIconKey::Window { owner: 0x100, uid: 1 };
    let book = RectBook { cells: vec![(key, (100, 700, 116, 716))], chevron: Some((60, 700, 76, 716)), anchor: None };
    let ask = |part: u32, uid: u32, model: &mut TrayModel<u32>, book: &RectBook| {
        let mut copy = |bits: u32| Some(bits);
        take_payload(Some(PayloadKind::IconRect), &rect_payload(part, 0x100, uid, [0; 16]), (model, book), &OneApp, &mut copy)
    };
    let size = ask(2, 1, &mut model, &book);
    assert_eq!((size.reply, size.routing), (Some(16 | (16 << 16)), Routing::Local));
    assert_eq!(ask(1, 1, &mut model, &book).reply, Some(100 | (700 << 16)));
    let hidden = RectBook { cells: Vec::new(), ..book.clone() };
    assert_eq!(ask(1, 1, &mut model, &hidden).reply, Some(60 | (700 << 16)), "a hidden icon is behind the chevron");
    let anchored = RectBook { cells: Vec::new(), chevron: None, anchor: Some((10, 20, 30, 40)) };
    assert_eq!(ask(2, 1, &mut model, &anchored).reply, Some(20 | (20 << 16)));
    assert_eq!(ask(1, 9, &mut model, &book).reply, Some(0), "an icon not held");
    assert_eq!(ask(1, 1, &mut model, &RectBook::default()).reply, Some(0), "a tray never drawn");
}

#[test]
fn notices_go_in_order_and_requests_ahead_of_them_in_their_own_order() {
    let mut queue = ForwardQueue::default();
    assert!(queue.push_notice(1).taken);
    assert!(queue.push_notice(2).taken);
    assert!(queue.push_request(10));
    assert!(queue.push_request(11));
    assert!(queue.push_notice(3).taken);
    let order: Vec<(bool, i32)> = std::iter::from_fn(|| queue.pop()).map(|item| (item.request, item.payload)).collect();
    assert_eq!(order, [(true, 10), (true, 11), (false, 1), (false, 2), (false, 3)]);
    assert!(!queue.incomplete());
}

#[test]
fn past_the_bound_the_oldest_notice_makes_room_and_forwarding_is_incomplete() {
    let mut queue = ForwardQueue::default();
    for index in 0..256 {
        assert!(queue.push_notice(index).taken);
    }
    assert!(!queue.incomplete());
    assert_eq!(queue.push_notice(256), Pushed { taken: true, evicted: Some(0) }, "the oldest is handed back");
    assert!(queue.incomplete());
    assert_eq!((queue.len(), queue.pop().map(|item| item.payload)), (256, Some(1)));
    let mut full_of_requests = ForwardQueue::default();
    for index in 0..256 {
        assert!(full_of_requests.push_request(index));
    }
    assert!(!full_of_requests.push_request(256), "a request is never dropped for another");
    assert!(!full_of_requests.push_notice(257).taken);
    assert!(full_of_requests.incomplete());
}

#[test]
fn giving_back_closes_the_queue_and_drains_what_waits() {
    let mut queue = ForwardQueue::default();
    queue.push_notice(1);
    queue.push_notice(2);
    queue.close();
    assert!(queue.is_closed() && !queue.is_drained());
    assert!(!queue.push_notice(3).taken, "nothing more is taken");
    assert!(!queue.push_request(4));
    assert!(queue.incomplete(), "a message that reached Hexway after the close is one Explorer never had");
    let mut drained = ForwardQueue::default();
    drained.push_notice(1);
    drained.close();
    assert_eq!(drained.pop().map(|item| item.payload), Some(1));
    assert!(drained.is_drained());
    assert!(!drained.incomplete(), "a clean drain needs no broadcast");
    let mut late = ForwardQueue::default();
    late.push_notice(1);
    late.close();
    late.abandon();
    assert!(late.is_drained() && late.incomplete());
    let mut failed = ForwardQueue::<i32>::default();
    failed.note_failed();
    assert!(failed.incomplete());
}

#[test]
fn a_badge_notice_replaces_the_one_waiting_for_its_window_and_call_and_goes_last() {
    let mut queue = ForwardQueue::default();
    assert!(queue.push_keyed_notice((7, 0x441), 1).taken);
    assert!(queue.push_keyed_notice((7, 0x440), 2).taken);
    assert!(queue.push_notice(3).taken);
    assert!(queue.push_keyed_notice((7, 0x441), 4).taken);
    assert!(queue.push_keyed_notice((8, 0x441), 5).taken);
    let order: Vec<i32> = std::iter::from_fn(|| queue.pop()).map(|item| item.payload).collect();
    assert_eq!(order, [2, 3, 4, 5], "the newest state goes after the value it followed");
    assert!(!queue.incomplete(), "a replaced notice is no loss");
    let mut flood = ForwardQueue::default();
    for value in 0..10_000 {
        flood.push_keyed_notice((7, 0x440), value);
    }
    assert_eq!((flood.len(), flood.pop().map(|item| item.payload)), (1, Some(9999)));
    flood.close();
    assert!(!flood.push_keyed_notice((7, 0x440), 1).taken);
    assert!(!flood.incomplete(), "a badge notice after the close is the caller's miss");
    let mut late = ForwardQueue::default();
    late.push_keyed_notice((7, 0x440), 1);
    late.push_notice(2);
    late.close();
    assert_eq!(late.abandon(), [1, 2], "what was dropped comes back");
    assert!(late.incomplete());
}

#[test]
fn a_badge_notice_pushed_out_past_the_bound_is_handed_back_whoever_pushed() {
    let mut queue = ForwardQueue::default();
    assert!(queue.push_keyed_notice((7, 0x441), -1).taken);
    for index in 0..255 {
        assert_eq!(queue.push_notice(index).evicted, None);
    }
    assert_eq!(queue.push_notice(255), Pushed { taken: true, evicted: Some(-1) }, "a tray copy pushed the badge out");
    assert_eq!(queue.push_keyed_notice((8, 0x440), 256), Pushed { taken: true, evicted: Some(0) }, "a badge pushes out the oldest too");
    assert_eq!(queue.len(), 256);
    let mut requests = ForwardQueue::default();
    for index in 0..256 {
        requests.push_request(index);
    }
    assert_eq!(requests.push_keyed_notice((7, 0x441), 999), Pushed { taken: false, evicted: None }, "the caller's miss");
}

#[test]
fn the_waits_stay_inside_the_seven_seconds_an_app_gives_its_call() {
    assert_eq!((NOTICE_TIMEOUT, REQUEST_TIMEOUT, REQUEST_WAIT, DRAIN_WAIT), (3000, 1500, 4600, 5000));
    // An in-flight notice and the request itself, inside the app's own wait.
    const { assert!(REQUEST_WAIT >= NOTICE_TIMEOUT + REQUEST_TIMEOUT && REQUEST_WAIT < 7000) };
}
