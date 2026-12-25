//! The window list surface's window: created once, hidden, and opened over a
//! bar's button (or off the run chip, for its menu) by the click that asks
//! for it, taking the foreground then so its keys arrive here, or by a hover
//! as a preview that never takes it; `flyout_place` puts it in place. It
//! closes on Esc, on a click away (the focus stays where that click put it),
//! and on any bar; closing without choosing a window gives the focus back to
//! the window that was active when it opened, first, so Windows never
//! activates whatever is next in between. It comes in from the bar and leaves
//! with its exit, as its kind's motion says. Field order is drop order: the live
//! thumbnails unregister, then the submenu's surface and window go, then the
//! surface releases, then the window goes.

// Submodules.
mod cascade_place;
mod flyout_place;
mod jump_menu;
mod jump_submenus;
mod jump_worker;
mod leading_place;
mod menu_choices;
mod preview_follow;
mod quick_link;
mod submenu;

pub(in crate::app) use jump_worker::JumpLists;

// -- Crate Imports --
use submenu::SubmenuWindow;
use super::AppState;
use super::close_routing::flyout_close_steps;
use super::previews::PreviewState;
use super::start_lifecycle::toward_bar;
use super::surface_exit::{ClosePlan, CloseStep, ReturnTarget, SurfaceId, close_plan};
use super::timers::{FLYOUT_DEADLINE_TIMER, FLYOUT_MOTION_TIMER};
use crate::app::windows::menu_capture::MenuCapture;
use crate::error::Error;
use crate::platform::{
    ForeignWindow, Monitor, PhysicalSize, ScreenRectangle, ThumbnailLink, Window, WindowHandle,
    create_flyout_window, return_focus,
};
use crate::render::{LogicalRect, MotionScale, Presence, RenderDevice, SurfaceOpacity, WindowSurface};
use crate::ui::motion::MENU;
use crate::ui::{FlyoutKind, WindowButtonHit, WindowFlyout};

/// The surface's window and what it shows.
pub(super) struct FlyoutInstance {
    pub(super) handle: WindowHandle,
    /// Live previews of the windows its cards show, by window id.
    pub(super) thumbnails: Vec<(u64, ThumbnailLink)>,
    /// The submenu's own window beside it.
    pub(super) submenu: SubmenuWindow,
    pub(super) surface: WindowSurface,
    pub(super) flyout: Option<WindowFlyout>,
    /// The bar and the button it was opened from.
    pub(super) opened_for: Option<(WindowHandle, WindowButtonHit)>,
    /// The window active when it opened: the focus goes back to it.
    pub(super) return_to: Option<ForeignWindow>,
    /// The windows a menu showed when it opened: its close rows act on these alone.
    pub(super) captured: MenuCapture,
    /// The windows its rows show, each with the generation it had then: a
    /// card acts only on the window it showed.
    pub(super) shown: Vec<(ForeignWindow, u32)>,
    /// Wheel movement short of a notch, kept for the next turn.
    pub(super) wheel_rest: i32,
    pub(super) visible: bool,
    /// What it showed while it leaves with its exit.
    pub(super) leaving: Option<FlyoutKind>,
    /// The hover's hold on a preview, and its motion.
    pub(super) preview: PreviewState,
    /// Where the bar's menu opens, in the bar's DIPs, while it is open.
    pub(super) anchor: Option<LogicalRect>,
    /// The button it was last placed beside, in the bar's DIPs.
    pub(super) placed_on: Option<LogicalRect>,
    pub(super) window: Window,
}

impl FlyoutInstance {
    pub(super) fn new(
        render_device: &RenderDevice,
        monitors: &[Monitor],
    ) -> Result<FlyoutInstance, Error> {
        let monitor = monitors
            .iter()
            .find(|monitor| monitor.is_primary)
            .unwrap_or(&monitors[0]);
        let placement = ScreenRectangle {
            left: monitor.work_area.left,
            top: monitor.work_area.top,
            right: monitor.work_area.left + 64,
            bottom: monitor.work_area.top + 64,
        };
        let window = create_flyout_window(placement)?;
        let mut surface = render_device.create_window_surface(
            window.handle(),
            PhysicalSize {
                width: 64,
                height: 64,
            },
            monitor.dpi,
            SurfaceOpacity::Translucent,
        )?;
        surface.set_presence(Presence::Hidden, MotionScale::Off)?;
        window.handle().set_activatable(false);
        let submenu = SubmenuWindow::new(render_device, placement, monitor.dpi)?;
        Ok(FlyoutInstance {
            handle: window.handle(),
            thumbnails: Vec::new(),
            submenu,
            surface,
            flyout: None,
            opened_for: None,
            return_to: None,
            captured: MenuCapture::default(),
            shown: Vec::new(),
            wheel_rest: 0,
            visible: false,
            leaving: None,
            preview: PreviewState::default(),
            anchor: None,
            placed_on: None,
            window,
        })
    }
}

impl AppState {
    /// Open `flyout` over `hit` on the bar `bar`, the focus to go back to
    /// `return_to` when it closes without choosing a window.
    pub(super) fn open_flyout(
        &mut self,
        bar: WindowHandle,
        hit: WindowButtonHit,
        flyout: WindowFlyout,
        return_to: Option<ForeignWindow>,
    ) {
        self.end_preview_motion();
        self.close_status_flyout(false);
        self.drop_hover_card();
        let kind = flyout.kind();
        self.settle_exit(SurfaceId::Flyout, (self.flyout.leaving, kind), true);
        if !matches!(kind, FlyoutKind::BarMenu | FlyoutKind::Capture | FlyoutKind::QuickLink | FlyoutKind::AppMenu | FlyoutKind::Naming) {
            self.flyout.anchor = None;
        }
        self.flyout.flyout = Some(flyout);
        self.flyout.opened_for = Some((bar, hit));
        self.flyout.return_to = return_to;
        self.flyout.preview.refused.clear();
        // A surface already up swaps in place; one opening, or turning back
        // mid-exit, comes in from the bar.
        let token = kind.motion();
        let presence = match self.flyout.visible {
            true => Presence::Rest(1.0),
            false => Presence::ShowFrom {
                offset: toward_bar(self.bar_edge(bar), token.enter_distance()),
                timing: token.enter,
            },
        };
        let _ = self.flyout.surface.set_presence(presence, self.motion_scale);
        self.place_and_draw_flyout();
        if !self.flyout.visible {
            return;
        }
        // Held, it takes activation and clicks, whatever an exit left.
        self.flyout.handle.set_activatable(true);
        self.flyout.handle.set_click_through(false);
        self.flyout.window.show_activated();
        self.flyout.handle.watch_first_hit_test();
        self.trace_flyout_state(false);
        self.flyout.handle.take_keyboard_focus();
        // A top-most surface that does not have the focus would swallow
        // clicks and never see Esc: it stays closed instead.
        if !self.flyout.handle.is_foreground() {
            self.close_flyout(false);
            eprintln!("hexway: the window list could not take the focus, so it stays closed");
            return;
        }
        // No button shows as active while the surface is in front.
        self.refresh_window_lists();
    }

    /// Close the surface. When nothing was chosen, the focus goes back first
    /// to the window that was active when it opened. A surface that held the
    /// focus leaves with its exit; a preview, faded already, hides.
    pub(super) fn close_flyout(&mut self, give_focus_back: bool) {
        if !self.flyout.visible {
            return;
        }
        let held = self.flyout.flyout.as_ref().filter(|flyout| flyout.is_held()).map(WindowFlyout::kind);
        let target = match (give_focus_back, self.flyout.return_to) {
            (false, _) => ReturnTarget::HandedOver,
            (true, Some(_)) => ReturnTarget::Window,
            (true, None) => ReturnTarget::Nowhere,
        };
        let plan = match held {
            Some(_) => close_plan(self.exit_motion(), self.flyout.handle.is_foreground(), target),
            None => ClosePlan::HideNow,
        };
        let token = held.map_or(MENU, FlyoutKind::motion);
        let edge = self.flyout.opened_for.and_then(|(bar, _)| self.bar_edge(bar));
        let leave = Presence::LeaveTo { offset: toward_bar(edge, token.exit_distance()), timing: token.exit };
        self.flyout.leaving = held;
        self.flyout.visible = false;
        self.drop_hover_card();
        self.flyout.thumbnails.clear();
        self.end_preview_motion();
        for step in flyout_close_steps(give_focus_back, plan) {
            match step {
                CloseStep::Submenu => self.end_submenu(plan != ClosePlan::HideNow, token.exit),
                CloseStep::ReturnFocus => self.flyout.return_to.into_iter().for_each(return_focus),
                CloseStep::Leave => {
                    if !self.begin_exit(SurfaceId::Flyout, leave, (true, None)) {
                        self.hide_left(SurfaceId::Flyout);
                    }
                }
                CloseStep::Hide => self.flyout.window.hide(),
                CloseStep::ClearPresence => {
                    let surface = &mut self.flyout.surface;
                    let cleared = surface.set_presence(Presence::Hidden, MotionScale::Off).and_then(|()| surface.commit());
                    if let Err(error) = cleared {
                        self.note_render_failure("window list surface hide failed", &error);
                    }
                }
            }
        }
        self.flyout.flyout = None;
        self.flyout.opened_for = None;
        self.flyout.anchor = None;
        self.flyout.captured = MenuCapture::default();
        self.flyout.shown.clear();
        self.flyout.wheel_rest = 0;
        self.host.handle().stop_timer(FLYOUT_DEADLINE_TIMER);
        self.host.handle().stop_timer(FLYOUT_MOTION_TIMER);
        self.flyout.handle.set_activatable(false);
        self.clear_member_underline();
        self.sync_run_chip_hold();
        self.refresh_window_lists();
    }

    /// Whether the surface is open and holding the focus for `hit` on `bar`;
    /// a preview is not.
    pub(super) fn flyout_open_for(&self, bar: WindowHandle, hit: WindowButtonHit) -> bool {
        self.flyout.visible
            && self.flyout.opened_for == Some((bar, hit))
            && self
                .flyout
                .flyout
                .as_ref()
                .is_some_and(WindowFlyout::is_held)
    }
}
