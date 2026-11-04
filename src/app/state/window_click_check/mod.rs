//! The check after a switch from a pinned window button, Win+number or the
//! overflow list's one-window choice (`click_net`). It arms when a plain
//! switch or minimize reached a window nobody can see, read as the window
//! the switch brings forward, and the pin runs with nothing to ask. A window
//! of the app or of the button coming forward, a flash of the button's
//! window, another press on a bar (a double-click's second aside), another
//! button's click or Start opening ends it. Still armed at its one-shot
//! deadline with nothing of the app showing, it launches the pin the way a
//! button with no window does, keeps the window it gave up on off the bars,
//! and holds the button's plain launches while that launch starts. The
//! click's trace line is made in `slot_trace`.

// Submodules.
mod ghosts;
mod slot_trace;

// -- Std Imports --
use std::time::Instant;

// -- Crate Imports --
use super::AppState;
use super::timers::{CLICK_CHECK_TIMER, CLICK_CHECK_WAIT};
use crate::app::windows::click_net::{
    Arming, ClickCheck, DeadlineFacts, NetClick, NetEvent, arming, clears, counts_forward, fires, keeps_check,
    next_check, second_click, shows,
};
use crate::app::windows::click_trace::NetLine;
use crate::app::windows::clicks::ClickAct;
use crate::app::windows::grouping::ListSlot;
use crate::app::windows::model::WindowEntry;
use crate::app::windows::slot_launch::launch_asks;
use crate::platform::{
    Foreground, ForeignWindow, WindowHandle, WindowPresence, double_click_time, foreground, switch_target_presence,
    trace_click, window_presence_bits, window_process,
};
use crate::ui::{StartRun, WindowButtonHit};

/// A window a switch reached, and how the window it brought forward showed.
pub(super) type Looked = Option<(ForeignWindow, Option<WindowPresence>)>;

impl AppState {
    /// A click on a window button finished: the check on that same button is
    /// handed back, for a click that does nothing to keep; any other ends.
    pub(super) fn take_click_check(&mut self, hit: WindowButtonHit) -> Option<ClickCheck<WindowHandle>> {
        let check = self.windows.net.check.take()?;
        if hit == WindowButtonHit::Slot(check.key) {
            return Some(check);
        }
        self.ended_click_check(NetEvent::OtherClick);
        None
    }

    /// How the window a switch to `bits` brings forward shows, for the check:
    /// read only for a button that stands for a pin.
    pub(super) fn look_for_check(&self, slot: &ListSlot, bits: isize) -> Looked {
        let window = self.windows.model.entry(bits).filter(|_| slot.pin.is_some())?.window();
        Some((window, switch_target_presence(window)))
    }

    /// Switch to `bits` of `slot` on `bar` for Win+number or a list's choice,
    /// under the check as a click is (`plain`: no modifier held).
    pub(super) fn activate_checked(&mut self, bar: WindowHandle, slot: &ListSlot, bits: isize, plain: bool) {
        let earlier = self.take_click_check(WindowButtonHit::Slot(slot.key));
        self.activate_window(bits, Some(slot.key));
        let looked = self.look_for_check(slot, bits);
        self.settle_click_check((bar, slot), (ClickAct::Activate(bits), plain), looked, earlier);
    }

    /// Whether `entry` may be chosen to switch to: listed, and never a window
    /// the check gave up on. Every pick of a window to bring forward asks it.
    pub(super) fn switchable(&self, entry: &WindowEntry) -> bool {
        self.windows.net.switchable(entry.is_listed(), entry.window())
    }

    /// Whether the button `key`'s fallback launch is still starting.
    pub(super) fn fallback_starting(&self, key: u64) -> bool {
        self.windows.net.fallback == Some(key) && self.windows.starting.is_pending(key, Instant::now())
    }

    /// Arm the check for a switch on `slot` of `bar` that asked `act`, when
    /// the window it reached (`looked`) shows nothing; `earlier` is the check
    /// this button held, which a click that does nothing keeps.
    pub(super) fn settle_click_check(
        &mut self,
        (bar, slot): (WindowHandle, &ListSlot),
        (act, plain): (ClickAct, bool),
        looked: Looked,
        earlier: Option<ClickCheck<WindowHandle>>,
    ) {
        let keeps = keeps_check(earlier.as_ref().is_some_and(|check| check.key == slot.key), act);
        if earlier.is_some() && !keeps {
            self.ended_click_check(NetEvent::OtherClick);
        }
        let armed = self
            .arm_for((bar, slot), (act, plain), looked)
            .filter(|_| self.host.handle().start_interval_timer(CLICK_CHECK_TIMER, CLICK_CHECK_WAIT).is_ok());
        self.windows.net.check = next_check(earlier, keeps, armed);
    }

    /// The check a switch arms, traced either way; `None` when it arms none.
    fn arm_for(
        &self,
        (bar, slot): (WindowHandle, &ListSlot),
        (act, plain): (ClickAct, bool),
        looked: Looked,
    ) -> Option<ClickCheck<WindowHandle>> {
        let pins = self.settings.session.store().pins();
        let pin = slot.pin.and_then(|index| pins.get(index)).map(|pin| pin.id.clone())?;
        let (window, target) = looked?;
        let click = NetClick { act, plain, pinned: true, starting: self.fallback_starting(slot.key) };
        let bits = window.bits();
        match arming(click, target, || self.pin_launch_asks(slot))? {
            Arming::Armed => {
                trace_click(|| NetLine::Armed { bits, pin: &pin }.to_string());
                let (key, minimized, armed_at) = (slot.key, matches!(act, ClickAct::Minimize(_)), Instant::now());
                Some(ClickCheck { key, pin, bar, window, minimized, armed_at })
            }
            arming => {
                trace_click(|| NetLine::NotArmed { bits, arming }.to_string());
                None
            }
        }
    }

    /// Whether launching the slot's pin, as the fallback would with no
    /// window, stops on a question first.
    fn pin_launch_asks(&self, slot: &ListSlot) -> bool {
        let bare = ListSlot { windows: Vec::new(), ..slot.clone() };
        let pins = self.settings.session.store().pins();
        let record = slot.pin.and_then(|index| pins.get(index)).map(|pin| pin.record_name());
        launch_asks(&self.slot_plan(&bare), |target| {
            let run = StartRun::Open { target: target.clone(), label: String::new(), record };
            self.ask_before(&run).is_some()
        })
    }

    /// The windows of the checked button other than the checked one.
    fn other_slot_windows(&self, check: &ClickCheck<WindowHandle>) -> Vec<isize> {
        let slot = self.slot_on(check.bar, check.key);
        let windows = slot.map(|slot| slot.windows).unwrap_or_default();
        windows.into_iter().filter(|bits| *bits != check.window.bits()).collect()
    }

    /// Windows came forward: one of the app, or another of the button, ends
    /// the check (after a minimize, only the app's own).
    pub(super) fn click_check_saw_foreground(&mut self, came_forward: &[isize]) {
        let Some(check) = &self.windows.net.check else {
            return;
        };
        let (after_minimize, process, others) = (check.minimized, check.window.process_id(), self.other_slot_windows(check));
        let counts = came_forward.iter().any(|bits| {
            let own = window_process(*bits) == Some(process);
            counts_forward(after_minimize, shows(window_presence_bits(*bits)), own, others.contains(bits))
        });
        self.meet_click_check(NetEvent::CameForward { counts });
    }

    /// A window flashed: a refused switch to a window of the button shows.
    pub(super) fn click_check_saw_flash(&mut self, bits: isize) {
        let Some(check) = &self.windows.net.check else {
            return;
        };
        let of_slot = check.window.bits() == bits || self.other_slot_windows(check).contains(&bits);
        self.meet_click_check(NetEvent::Flashed { of_slot });
    }

    /// A bar was pressed: anything but a double-click's second ends the check.
    pub(super) fn click_check_saw_press(&mut self, bar: WindowHandle) {
        let Some(check) = &self.windows.net.check else {
            return;
        };
        let second = second_click(check.bar == bar, check.armed_at.elapsed(), double_click_time());
        self.meet_click_check(NetEvent::BarPress { second_click: second });
    }

    /// Start opened: the person moved on.
    pub(super) fn click_check_saw_start(&mut self) {
        self.meet_click_check(NetEvent::StartOpened);
    }

    fn meet_click_check(&mut self, event: NetEvent) {
        if self.windows.net.check.is_some() && clears(event) {
            self.windows.net.check = None;
            self.ended_click_check(event);
        }
    }

    fn ended_click_check(&mut self, event: NetEvent) {
        self.host.handle().stop_timer(CLICK_CHECK_TIMER);
        trace_click(|| NetLine::Cleared(event).to_string());
    }

    /// The check's wait ended: with nothing of the app showing, the pin is
    /// launched as a button with no window would, and the window it gave up
    /// on is kept off the bars.
    pub(super) fn on_click_check_timer(&mut self) {
        self.host.handle().stop_timer(CLICK_CHECK_TIMER);
        let Some(check) = self.windows.net.check.take() else {
            return;
        };
        let process = check.window.process_id();
        let front_of_process_shows = match foreground() {
            Foreground::Window(bits) => window_process(bits) == Some(process) && shows(window_presence_bits(bits)),
            Foreground::Hexway | Foreground::Nothing => false,
        };
        let slot_window_shows = self.other_slot_windows(&check).into_iter().any(|bits| shows(window_presence_bits(bits)));
        let facts = DeadlineFacts { target: switch_target_presence(check.window), front_of_process_shows, slot_window_shows };
        let bits = check.window.bits();
        if !fires(facts) {
            trace_click(|| NetLine::Showed { bits }.to_string());
            return;
        }
        let Some(slot) = self.slot_on(check.bar, check.key).filter(|slot| slot.pin.is_some()) else {
            trace_click(|| NetLine::PinGone.to_string());
            return;
        };
        trace_click(|| NetLine::Fired { pin: &check.pin }.to_string());
        self.mark_ghost(check.window);
        self.windows.net.fallback = Some(slot.key);
        self.launch_slot(&ListSlot { windows: Vec::new(), ..slot }, false, true);
        self.refresh_window_lists();
    }
}
