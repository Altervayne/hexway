//! The tray thread: it owns the tray windows, the model of live icons, the
//! badge book, the role's hold and the foreground hook, and pumps its own
//! messages, so a
//! nested pump on the UI thread can never drop an app's message and nothing
//! an app sends ever waits on the UI. It answers an app before anything is
//! forwarded, queues the copy for the forwarding thread, and hands the model
//! to the UI as a whole value, paced, behind an undroppable signal; only the
//! probe icon's payloads stay out of the model and wait on Explorer. Giving
//! the role back stops the hold first, lowers the window so apps find
//! Explorer's, lets the queue drain, destroys the windows, and only then, if
//! a copy ever failed to reach Explorer, tells every app to add its icons
//! again.

// -- Std Imports --
use std::cell::{Cell, RefCell};
use std::sync::Arc;
use std::sync::atomic::Ordering;
use std::sync::mpsc::Sender;
use std::time::Instant;

// -- Windows Imports --
use windows::Win32::UI::Accessibility::{HWINEVENTHOOK, SetWinEventHook, UnhookWinEvent};
use windows::Win32::UI::WindowsAndMessaging::{
    DispatchMessageW, EVENT_SYSTEM_FOREGROUND, GetMessageW, MSG, PostQuitMessage, TranslateMessage, WINEVENT_OUTOFCONTEXT,
};

// -- Crate Imports --
use super::TrayShared;
use super::badge_asks::give_back_badges;
use super::badge_events::{BadgeDesk, publish_badges};
use super::forwarder::{AnswerSlot, CopyOutgoing, ForwardLane, Outgoing};
use super::probe_seen::receive_probe;
use super::shell_trays::{ExplorerTray, broadcast_taskbar_created, look};
use super::start_trace::trace_start;
use super::tray_events::{arm_missed_icon, pace, perform, publish};
use super::tray_facts::{SystemFacts, TrayIconCopy};
use super::tray_hooks::{follow_explorer_reorders, foreground_changed};
use super::tray_window::{TrayWindows, create_tray_windows, destroy_tray_windows, lower_tray_window, remove_taskband_property};
use crate::platform::WorkerPoster;
use crate::platform::appbar_autohide::held_auto_hide_slots;
use crate::tray::{
    BadgeBook, DRAIN_WAIT, ForwardQueue, PaceStep, PublishPacer, PromotedEntry, REQUEST_WAIT, RefusalTally, RoleHold, Routing,
    PayloadKind, RectBook, TrayModel, auto_hide_answer, payload_kind, take_payload,
};

/// What the tray thread keeps.
pub(super) struct TrayThread {
    pub(super) windows: TrayWindows,
    pub(super) hook: HWINEVENTHOOK,
    /// The hook on Explorer's z-order changes, and the Explorer it follows.
    pub(super) reorder_hook: HWINEVENTHOOK,
    pub(super) reorder_process: u32,
    pub(super) model: TrayModel<Arc<TrayIconCopy>>,
    pub(super) role: RoleHold,
    pub(super) pacer: PublishPacer,
    pub(super) clock: Instant,
    pub(super) explorer: ExplorerTray,
    pub(super) lane: Arc<ForwardLane>,
    pub(super) shared: Arc<TrayShared>,
    pub(super) poster: WorkerPoster,
    pub(super) promoted: Vec<PromotedEntry>,
    pub(super) unsaid: RefusalTally,
    pub(super) said: Option<Instant>,
    pub(super) badges: BadgeDesk,
}

impl TrayThread {
    pub(super) fn now(&self) -> u64 {
        self.clock.elapsed().as_millis() as u64
    }
}

thread_local! {
    static TRAY_THREAD: RefCell<Option<TrayThread>> = const { RefCell::new(None) };
    /// Set while this thread broadcasts `TaskbarCreated`, which reaches its
    /// own window at once and is no Explorer restart.
    pub(super) static BROADCASTING: Cell<bool> = const { Cell::new(false) };
}

pub(super) fn with_thread<T>(work: impl FnOnce(&mut TrayThread) -> T) -> Option<T> {
    TRAY_THREAD.with(|cell| cell.try_borrow_mut().ok()?.as_mut().map(work))
}

/// The tray thread's body: make the windows, say so on `ready` with the tray
/// window's bits, take the role, pump until given back, then let it go.
pub(super) fn run_tray_thread(
    shared: Arc<TrayShared>,
    lane: Arc<ForwardLane>,
    poster: WorkerPoster,
    ready: Sender<Result<isize, u32>>,
) {
    let windows = match create_tray_windows() {
        Ok(windows) => windows,
        Err(code) => {
            lane.with_queue(ForwardQueue::close);
            let _ = ready.send(Err(code));
            return;
        }
    };
    // SAFETY: an out-of-context hook on this thread, which pumps messages
    // for it until it is unhooked below.
    let hook = unsafe {
        SetWinEventHook(EVENT_SYSTEM_FOREGROUND, EVENT_SYSTEM_FOREGROUND, None, Some(foreground_changed), 0, 0, WINEVENT_OUTOFCONTEXT)
    };
    let state = TrayThread {
        windows,
        hook,
        reorder_hook: HWINEVENTHOOK::default(),
        reorder_process: 0,
        model: TrayModel::of_generation(shared.role_epoch),
        role: RoleHold::default(),
        pacer: PublishPacer::default(),
        clock: Instant::now(),
        explorer: ExplorerTray::default(),
        lane,
        shared,
        poster,
        promoted: Vec::new(),
        unsaid: RefusalTally::default(),
        said: None,
        badges: BadgeDesk::new(windows.taskband),
    };
    TRAY_THREAD.with(|cell| *cell.borrow_mut() = Some(state));
    trace_start("tray window ready", String::new);
    let heard = ready.send(Ok(windows.tray.0 as isize)).is_ok();
    // The UI gave up waiting: the role is never taken, and the windows go.
    if !heard || shared_abandoned() {
        if let Some(state) = TRAY_THREAD.with(|cell| cell.borrow_mut().take()) {
            let_go(state);
        }
        return;
    }
    let taken = with_thread(|state| {
        let seen = look(state.windows.tray, &mut state.explorer);
        state.role.take(seen)
    });
    perform(taken.unwrap_or_default());
    trace_start("tray first", String::new);
    follow_explorer_reorders();
    pump();
    let Some(state) = TRAY_THREAD.with(|cell| cell.borrow_mut().take()) else {
        return;
    };
    let_go(state);
}

/// Whether the UI stopped waiting for this tray to start.
fn shared_abandoned() -> bool {
    with_thread(|state| state.shared.abandoned()).unwrap_or(true)
}

fn pump() {
    let mut message = MSG::default();
    // SAFETY: the standard loop on this thread's queue; it ends on `WM_QUIT`
    // or a failure.
    unsafe {
        while GetMessageW(&mut message, None, 0, 0).0 > 0 {
            let _ = TranslateMessage(&message);
            DispatchMessageW(&message);
        }
    }
}

/// Give the role back: unhook, lower, stop naming the tray window to the
/// taskbar list, drain, destroy, ask the windows whose badges Explorer may
/// lack to send them again, then broadcast only when the tray's own
/// forwarding was ever incomplete.
fn let_go(mut state: TrayThread) {
    // SAFETY: the hook this thread set, removed once.
    unsafe {
        let _ = UnhookWinEvent(state.hook);
        if !state.reorder_hook.is_invalid() {
            let _ = UnhookWinEvent(state.reorder_hook);
        }
    }
    lower_tray_window(state.windows);
    remove_taskband_property(state.windows);
    state.lane.with_queue(ForwardQueue::close);
    let mut dropped = Vec::new();
    if !state.lane.wait_drained(DRAIN_WAIT) {
        dropped = state.lane.with_queue(ForwardQueue::abandon).unwrap_or_default();
    }
    destroy_tray_windows(state.windows);
    give_back_badges(&mut state, dropped);
    if state.lane.with_queue(|queue| queue.incomplete()).unwrap_or(true) {
        broadcast_taskbar_created();
    }
    state.model = TrayModel::of_generation(state.shared.role_epoch);
    state.badges.book = BadgeBook::default();
    state.promoted.clear();
    state.role.give_back();
    publish(&mut state);
    publish_badges(&mut state);
}

/// A payload of `kind` arrived with `wparam`: answer it, then queue its copy.
pub(super) fn receive_copy(kind: usize, wparam: usize, bytes: Vec<u8>) -> isize {
    // Nothing reaches Explorer's tray any more: the role goes back.
    if with_thread(|state| state.lane.broken.load(Ordering::Relaxed)).unwrap_or(false) {
        // SAFETY: ends this thread's own loop.
        unsafe { PostQuitMessage(0) };
        return 0;
    }
    if let Some(reply) = receive_probe(kind, wparam, &bytes) {
        return reply;
    }
    // Which window hides on an edge is answered from Hexway's own bars,
    // never with Explorer's hidden taskbar, and goes no further.
    if payload_kind(kind) == Some(PayloadKind::Appbar) {
        if let Some(answer) = auto_hide_answer(&bytes, &held_auto_hide_slots()) {
            return answer;
        }
    }
    let taken = with_thread(|state| {
        let asks_where = payload_kind(kind) == Some(PayloadKind::IconRect);
        let book = if asks_where { state.shared.book.lock().map(|book| book.clone()).unwrap_or_default() } else { RectBook::default() };
        let mut copy = |bits: u32| TrayIconCopy::copy_of(bits).map(Arc::new);
        let facts = SystemFacts::with_sender(wparam);
        let newest = |model: &TrayModel<Arc<TrayIconCopy>>| model.icons().iter().filter_map(|icon| Some(icon.balloon.as_ref()?.serial)).max();
        let before = newest(&state.model);
        let taken = take_payload(payload_kind(kind), &bytes, (&mut state.model, &book), &facts, &mut copy);
        // A balloon this copy brought is the newest the model holds.
        let balloon = newest(&state.model).filter(|after| before.is_none_or(|before| *after > before));
        let now = state.now();
        let step = state.model.take_change().map(|change| state.pacer.note(change, now));
        (taken, step, Arc::clone(&state.lane), balloon)
    });
    let Some((taken, step, lane, balloon)) = taken else {
        return 0;
    };
    if taken.missed {
        arm_missed_icon();
    }
    let reply = match taken.routing {
        Routing::Notice => {
            let pushed = lane.with_queue(|queue| queue.push_notice(Outgoing::Copy(CopyOutgoing { kind, wparam, bytes, answer: None, balloon })));
            lane.badge_misses.note_lost(pushed.and_then(|pushed| pushed.evicted));
            taken.reply.unwrap_or(0)
        }
        Routing::Request => {
            let slot = Arc::new(AnswerSlot::default());
            let outgoing = Outgoing::Copy(CopyOutgoing { kind, wparam, bytes, answer: Some(Arc::clone(&slot)), balloon });
            let queued = lane.with_queue(|queue| queue.push_request(outgoing)).unwrap_or(false);
            if queued { slot.wait(REQUEST_WAIT) as isize } else { 0 }
        }
        Routing::Local => taken.reply.unwrap_or(0),
    };
    pace(step.unwrap_or(PaceStep::Idle));
    reply
}
