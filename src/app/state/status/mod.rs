//! The status window: one window apart from the window list's, created once
//! and hidden, showing one status panel at a time, opened by a left click on
//! its element and taking the foreground then so its keys arrive here. Only
//! one of Start, the window list surface and a status panel is open at once.
//! It closes on Esc and Alt+F4, on a click away, on a press on any bar, when
//! Start opens, and when its bar goes; closing gives the focus back to the
//! window active when it opened, first, so Windows never activates whatever
//! is next in between. Field order is drop order: the surface releases, then
//! the window goes.

// Submodules.
mod calendar_panel;
mod card_owners;
mod connection_view;
mod connectivity;
mod core_audio;
mod history_card;
mod hover_card;
mod indicator_view;
mod indicators_worker;
#[cfg(test)]
mod indicators_worker_tests;
mod media_worker;
#[cfg(test)]
mod media_worker_tests;
mod mixer_rows;
mod network_worker;
#[cfg(test)]
mod network_worker_tests;
mod panel_actions;
mod panel_window;
mod placement;
mod power;
mod quick_settings_panel;
mod quiet_menu;
mod quiet_side;
mod radio_actions;
mod radio_side;
#[cfg(test)]
mod radio_side_tests;
mod sound_worker;
mod startup_reveal;
#[cfg(test)]
mod sound_worker_tests;
mod status_images;
mod status_input;
mod status_menu;
mod status_press;
mod status_side;
mod status_view;
mod volume_chip;

pub(in crate::app) use indicators_worker::IndicatorsWorker;
pub(in crate::app) use media_worker::MediaWorker;
pub(in crate::app) use network_worker::NetworkWorker;
pub(in crate::app) use sound_worker::SoundWorker;
pub(super) use placement::banner_placement;
#[cfg(test)]
pub(in crate::app) use radio_actions::QUIT_WAIT as BLUETOOTH_QUIT_WAIT;
pub(super) use quiet_side::now_utc;
pub(super) use status_side::StatusSide;

// -- Crate Imports --
use super::AppState;
use super::glass::GlassStand;
use super::start_lifecycle::toward_bar;
use super::surface_exit::{CloseStep, ReturnTarget, SurfaceId, close_plan, close_steps};
use crate::app::status::PanelToggle;
use crate::error::Error;
use crate::platform::{
    ForeignWindow, Monitor, PhysicalSize, ScreenRectangle, ShellSurfaceKind, Window, WindowHandle,
    create_status_window, return_focus, trace_click,
};
use crate::render::{MotionScale, Presence, RenderDevice, SurfaceOpacity, WindowSurface};
use crate::ui::motion::PANEL;
use crate::ui::{ModuleKind, StartAnchor, StatusPanel, WidgetAction};

/// What a status element opens.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(in crate::app) enum StatusKind {
    /// The clock's calendar.
    Calendar,
    /// The status cluster's quick settings.
    QuickSettings,
    /// The media controls' panel.
    Media,
    /// The tray's hidden icons, from its chevron.
    Tray,
    /// The History element's recent entries.
    History,
    /// The clipboard history, opened from Start, and no element's.
    Hexboard,
}

impl StatusKind {
    /// The panel a bar click asks for, if it asks for one.
    pub(in crate::app) fn of_action(action: WidgetAction) -> Option<StatusKind> {
        match action {
            WidgetAction::OpenCalendar => Some(StatusKind::Calendar),
            WidgetAction::OpenQuickSettings => Some(StatusKind::QuickSettings),
            WidgetAction::OpenMedia => Some(StatusKind::Media),
            WidgetAction::OpenTray => Some(StatusKind::Tray),
            WidgetAction::OpenHistory => Some(StatusKind::History),
            _ => None,
        }
    }
}

/// The status window and what it shows.
pub(super) struct StatusFlyoutInstance {
    pub(super) handle: WindowHandle,
    pub(super) surface: WindowSurface,
    pub(super) glass: GlassStand,
    pub(super) panel: Option<StatusPanel>,
    /// The bar and the element it was opened from, and where on the bar.
    pub(super) opened_for: Option<(WindowHandle, StatusKind)>,
    pub(super) anchor: Option<StartAnchor>,
    /// The window active when it opened: the focus goes back to it.
    pub(super) return_to: Option<ForeignWindow>,
    /// What was in front at the last press on a status element.
    pub(super) press_return: Option<ForeignWindow>,
    /// The Windows shell surface a bar's last left press took the foreground
    /// from, until its release.
    pub(super) press_front: Option<ShellSurfaceKind>,
    /// Wheel movement short of a notch, kept for the next turn.
    pub(super) wheel_rest: i32,
    pub(super) visible: bool,
    /// The panel it showed while it leaves with its exit.
    pub(super) leaving: Option<StatusKind>,
    pub(super) toggle: PanelToggle<WindowHandle, StatusKind>,
    pub(super) window: Window,
}

impl StatusFlyoutInstance {
    pub(super) fn new(
        render_device: &RenderDevice,
        monitors: &[Monitor],
    ) -> Result<StatusFlyoutInstance, Error> {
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
        let window = create_status_window(placement)?;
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
        Ok(StatusFlyoutInstance {
            handle: window.handle(),
            surface,
            glass: GlassStand::default(),
            panel: None,
            opened_for: None,
            anchor: None,
            return_to: None,
            press_return: None,
            press_front: None,
            wheel_rest: 0,
            visible: false,
            leaving: None,
            toggle: PanelToggle::default(),
            window,
        })
    }
}

impl AppState {
    /// Close the status window. The focus goes back first to the window that
    /// was active when it opened, unless the focus already went elsewhere;
    /// then the panel leaves with its exit, settling back toward its bar.
    pub(super) fn close_status_flyout(&mut self, give_focus_back: bool) {
        if !self.status_flyout.visible {
            return;
        }
        trace_click(|| format!("status panel {:?} closes, focus back {give_focus_back}", self.panel_traced()));
        self.drop_hover_card();
        self.forget_face_menu();
        let target = match (give_focus_back, self.status_flyout.return_to) {
            (false, _) => ReturnTarget::HandedOver,
            (true, Some(_)) => ReturnTarget::Window,
            (true, None) => ReturnTarget::Nowhere,
        };
        let plan = close_plan(self.exit_motion(), self.status_flyout.handle.is_foreground(), target);
        let leave = self.panel_leave();
        let instance = &mut self.status_flyout;
        instance.visible = false;
        instance.leaving = instance.opened_for.map(|(_, kind)| kind);
        instance.toggle.closed();
        for step in close_steps(give_focus_back, plan) {
            match step {
                CloseStep::ReturnFocus => self.status_flyout.return_to.into_iter().for_each(return_focus),
                CloseStep::Leave if self.begin_exit(SurfaceId::Status, leave, (true, None)) => {}
                // Its presence goes to hidden with its window.
                CloseStep::Leave | CloseStep::Hide => self.hide_left(SurfaceId::Status),
                CloseStep::ClearPresence | CloseStep::Submenu => {}
            }
        }
        let instance = &mut self.status_flyout;
        instance.panel = None;
        instance.anchor = None;
        instance.wheel_rest = 0;
        instance.handle.set_activatable(false);
        if let Some((bar, kind)) = instance.opened_for.take() {
            self.mark_panel_open_on(bar, kind, false);
            self.view_closed(kind);
        }
        self.status_panel_closed();
        self.want_browse(None);
        self.release_pop_holds();
        self.refresh_window_lists();
    }

    /// How the panel leaves: toward its bar.
    fn panel_leave(&self) -> Presence {
        let edge = self.status_flyout.opened_for.and_then(|(bar, _)| self.bar_edge(bar));
        Presence::LeaveTo { offset: toward_bar(edge, PANEL.exit_distance()), timing: PANEL.exit }
    }

    /// Have the panel leave as it does when it closes, its window keeping the
    /// focus, unseen, until it is closed.
    pub(super) fn leave_keeping_focus(&mut self) {
        let (leave, motion) = (self.panel_leave(), self.exit_motion());
        let instance = &mut self.status_flyout;
        instance.handle.set_click_through(true);
        if let Err(error) = instance.surface.set_presence(leave, motion).and_then(|()| instance.surface.commit()) {
            self.note_render_failure("status surface leave failed", &error);
        }
        self.follow_panels();
    }

    /// The panel of `kind` closed, or another took its window: what it held for
    /// its pictures goes.
    fn view_closed(&mut self, kind: StatusKind) {
        match kind {
            StatusKind::History => self.history_view_closed(),
            StatusKind::Hexboard => self.board_closed(),
            StatusKind::Calendar | StatusKind::QuickSettings | StatusKind::Media | StatusKind::Tray => {}
        }
    }

    /// Show on a bar's element whether the panel of `kind` is open.
    pub(super) fn mark_panel_open_on(&mut self, bar_window: WindowHandle, kind: StatusKind, open: bool) {
        if let Some(bar_instance) = self.bar_for(bar_window) {
            let bar = &mut bar_instance.bar;
            let changed = match kind {
                StatusKind::Calendar => bar.set_calendar_open(open),
                StatusKind::QuickSettings => bar.set_status_panel_open(open.then_some(ModuleKind::QuickSettings)),
                StatusKind::Media => bar.set_status_panel_open(open.then_some(ModuleKind::Media)),
                StatusKind::Tray => bar.set_status_panel_open(open.then_some(ModuleKind::TrayChevron)),
                StatusKind::History => bar.set_status_panel_open(open.then_some(ModuleKind::History)),
                StatusKind::Hexboard => false,
            };
            if changed {
                bar_instance.handle.invalidate_all();
            }
        }
    }

    /// Whether the status window is open on `bar`.
    pub(super) fn status_open_on(&self, bar: WindowHandle) -> bool {
        self.status_flyout.visible
            && self.status_flyout.opened_for.is_some_and(|(open_bar, _)| open_bar == bar)
    }
}
