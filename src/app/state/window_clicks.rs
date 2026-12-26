//! Clicks on window buttons. What was in front is read at the press, before
//! anything a press does can move the foreground (an open Start hides on the
//! press). With a Hexway surface in front no window counts as active, so a
//! click brings back the window that was in front before the surface opened
//! instead of minimizing it; that window still orders the cycle. At the
//! release the click table decides, and any activation runs first, before the
//! open picker hides or anything slow happens, while the click's right to the
//! foreground is fresh. Every switch or minimize a click asks arms the
//! button's double-click guard, whatever Windows does with it. A plain click
//! on a pinned button whose switch reached a window nobody can see launches
//! the pin shortly after, unless something that shows came forward
//! (`window_click_check`).

// -- Std Imports --
use std::time::Instant;

// -- Crate Imports --
use super::AppState;
use super::own_window_keys::own_window;
use crate::app::windows::click_net::{held_by_fallback, plain_click};
use crate::app::windows::click_trace::{ClickExit, exit_line};
use crate::app::windows::clicks::{
    ClickAct, ClickButton, ClickInput, ClickStep, PressActive, PressSample, button_state,
    click_active, click_steps, decide_click,
};
use crate::app::windows::grouping::ListSlot;
use crate::app::windows::request_follow::ArrangeAct;
use crate::app::windows::restore_check::restore_watch;
use crate::app::windows::switch_rules::SwitchAttempt;
use crate::platform::{Activation, WindowHandle, bring_forward, double_click_time, foreground, trace_click};
use crate::ui::WindowButtonHit;

impl AppState {
    /// What is in front now, as the click rules read it.
    pub(super) fn press_active_now(&self) -> PressActive {
        let model = &self.windows.model;
        PressActive::from_foreground(
            foreground(),
            |bits| model.entry(bits).is_some_and(|entry| entry.is_listed()),
            |bits| model.entry(bits).is_some_and(|entry| entry.window().flags().minimized),
            model.active().map(|entry| entry.bits()),
        )
    }

    /// A press went down on a window button: remember what was in front.
    pub(super) fn sample_window_press(&mut self, bar: WindowHandle, hit: WindowButtonHit) {
        let active = match hit {
            WindowButtonHit::Slot(key) if own_window(key).is_some() => self.own_press_now(key),
            _ => self.press_active_now(),
        };
        self.windows.press = Some(PressSample { bar, hit, active });
    }

    /// The slot a bar shows under `key`.
    pub(super) fn slot_on(&self, bar: WindowHandle, key: u64) -> Option<ListSlot> {
        self.windows
            .slots_by_bar
            .iter()
            .find(|(window, _)| *window == bar)
            .and_then(|(_, slots)| slots.iter().find(|slot| slot.key == key))
            .cloned()
    }

    /// A click on a window button finished.
    pub(super) fn on_window_button_click(
        &mut self,
        bar: WindowHandle,
        hit: WindowButtonHit,
        input: ClickInput,
    ) {
        let press = self.windows.press.take();
        let active = click_active(press, &bar, hit, || self.press_active_now());
        let earlier = self.take_click_check(hit);
        let key = match hit {
            WindowButtonHit::Overflow => {
                if self.flyout_open_for(bar, hit) {
                    self.close_flyout(true);
                } else {
                    self.open_overflow_list(bar, active.previous);
                }
                return;
            }
            WindowButtonHit::Slot(key) => key,
            WindowButtonHit::Expand(key) => {
                self.toggle_hive_rows(key);
                return;
            }
            WindowButtonHit::ClosedMember { hive, row } => {
                self.on_member_row_click(hive, None, row);
                return;
            }
            WindowButtonHit::Child { slot, window } if self.hive_of_key(slot).is_some() => {
                self.on_member_row_click(slot, Some(window), 0);
                return;
            }
            WindowButtonHit::Child { slot, window } if input.button == ClickButton::Primary => {
                self.on_window_row_click(bar, slot, window);
                return;
            }
            WindowButtonHit::Child { slot, .. } | WindowButtonHit::NewWindow(slot) => {
                self.on_new_window_row_click(bar, slot);
                return;
            }
        };
        if self.hive_of_key(key).is_some() {
            trace_click(|| exit_line(key, ClickExit::Hive));
            if input.button == ClickButton::Primary {
                self.on_hive_click(bar, key, input.shift);
            }
            return;
        }
        if own_window(key).is_some() {
            trace_click(|| exit_line(key, ClickExit::OwnPane));
            if input.button == ClickButton::Primary {
                self.on_own_button_click(key, active);
            }
            return;
        }
        let Some(slot) = self.slot_on(bar, key) else {
            trace_click(|| exit_line(key, ClickExit::NotOnThisBar));
            return;
        };
        let tracked = (&self.windows.starting, &self.windows.guard);
        let picker_open = self.flyout_open_for(bar, hit);
        let state = button_state(&slot.windows, key, tracked, picker_open, (Instant::now(), double_click_time()));
        let mut plan = decide_click(state, active, input);
        self.trace_slot_click(&slot, (&state, active), (plan.act, input));
        if held_by_fallback(self.fallback_starting(key), plain_click(input), plan.act) {
            trace_click(|| exit_line(key, ClickExit::FallbackStarting));
            plan.act = ClickAct::Nothing;
        }
        let mut looked = None;
        for step in click_steps(plan) {
            if step.arms_guard() {
                self.windows.guard.arm(key, Instant::now());
            }
            match step {
                ClickStep::Activate(bits) => {
                    self.activate_window(bits, None);
                    looked = self.look_for_check(&slot, bits);
                }
                ClickStep::HidePicker { give_focus_back } => self.close_flyout(give_focus_back),
                ClickStep::Act(ClickAct::Minimize(bits)) => {
                    looked = self.look_for_check(&slot, bits);
                    self.close_flyout(false);
                    if let Some(entry) = self.windows.model.entry(bits) {
                        let window = entry.window();
                        self.arrange(window, ArrangeAct::Minimize);
                    }
                }
                ClickStep::Act(ClickAct::Launch { elevated }) => {
                    self.close_flyout(false);
                    self.launch_slot(&slot, elevated, input.button == ClickButton::Middle || input.shift);
                }
                ClickStep::Act(ClickAct::OpenPicker) => {
                    self.open_window_picker(bar, &slot, active.previous);
                }
                ClickStep::Act(ClickAct::Activate(_) | ClickAct::Nothing) => {}
            }
        }
        self.settle_click_check((bar, &slot), (plan.act, plain_click(input)), looked, earlier);
        // A preview the click did not hold goes with the click.
        if self.preview_showing().is_some() {
            self.close_flyout(false);
        }
    }

    /// Bring a window forward on behalf of the input being handled, arming
    /// the double-click guard of `guard_key` whatever happens. A switch Windows
    /// takes moves the active line at once; one it refuses shows only when
    /// Windows flashes the window; a window gone since makes the list read
    /// every window again. A minimized window run as administrator is looked
    /// at again shortly, and said on the run chip if it stays minimized.
    pub(super) fn activate_window(&mut self, bits: isize, guard_key: Option<u64>) {
        let Some(entry) = self.windows.model.entry(bits) else {
            return;
        };
        let window = entry.window();
        let now = Instant::now();
        if let Some(key) = guard_key {
            self.windows.guard.arm(key, now);
        }
        self.windows.last_attempt = Some(SwitchAttempt::new(bits, now));
        self.note_front_asked();
        let activation = bring_forward(window);
        trace_click(|| format!("activation of {bits:x}: {activation:?}"));
        let taken = match activation {
            Activation::Activated => true,
            Activation::NotTaken => false,
            Activation::Elevated { taken, .. } => taken,
            Activation::Gone => {
                self.reconcile_windows();
                return;
            }
        };
        if taken {
            self.windows.model.came_forward(bits);
            self.refresh_window_lists();
        }
        if let Some(switched) = restore_watch(activation) {
            self.watch_restore(window, switched);
        }
    }

    /// A flash right after Hexway's own switch to that window means Windows
    /// refused the switch; it shows as attention, and is said once.
    pub(super) fn note_flash(&mut self, bits: isize) {
        self.click_check_saw_flash(bits);
        let now = Instant::now();
        let refused = self
            .windows
            .last_attempt
            .is_some_and(|attempt| attempt.is_refused_by_flash(bits, now));
        if refused {
            self.windows.last_attempt = None;
            eprintln!("hexway: Windows kept the focus elsewhere and flashed the window instead");
        }
    }
}
