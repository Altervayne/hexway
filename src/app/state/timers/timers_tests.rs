//! The timer routing: every host timer reaches its own work, and a host id on
//! another window, or an unknown id, is ignored.

#[cfg(test)]
mod tests {
    use crate::app::state::timers::{
        APPS_SETTLE_TIMER, ARRANGER_WATCHDOG_TIMER, BAND_CHECK_TIMER, CALENDAR_RETRY_TIMER, CLICK_CHECK_TIMER, CLOCK_TIMER,
        DRAG_DWELL_TIMER,
        DRAG_FLIGHT_TIMER, DRAG_MERGE_TIMER, FACTS_RETRY_TIMER, FLYOUT_DEADLINE_TIMER, FLYOUT_MOTION_TIMER, GRAB_DEADLINE_TIMER,
        HIVE_SETTLE_TIMER, HOTKEY_RETRY_TIMER, IDENTIFY_TIMER, KEEP_REVERT_TIMER, LABEL_TIMER, MOVE_BAR_TIMER,
        NOTICE_TIMER, OUTLINE_TIMER, COPIED_FLASH_TIMER, OVERLAY_CUE_TIMER, OVERLAY_TIP_TIMER, PREVIEW_HIDE_TIMER, PREVIEW_SHOW_TIMER, RENDER_RECOVERY_TIMER,
        REQUEST_ANSWER_TIMER, RESTORE_CHECK_TIMER, ROUTINE_TIMER, SETTINGS_STATUS_TIMER, SETTLE_TIMER, SNAP_CHIP_TIMER,
        SHELL_RENEWAL_RETRY_TIMER, SHORTCUT_CAPTURE_TIMER, EXIT_TIMER, START_DEADLINE_TIMER,
        STARTING_TIMER, TOPOLOGY_SETTLE_TIMER, TimerTick, VOLUME_CHIP_TIMER, WATCH_TIMER, WINDOW_FACTS_TIMER,
        route_timer_tick,
    };
    use crate::app::state::timers::surface_timers::{
        ACCOUNT_NAME_TIMER, BALLOON_TIMER, CARD_FADED_TIMER, HOVER_CARD_TIMER, SurfaceTick, TRAY_BLINK_TIMER, TRAY_DRAG_REST_TIMER,
        SUBMENU_HOVER_TIMER, TRAY_MENU_TIMER,
    };
    use crate::platform::TimerId;

    /// Every timer id with the work it routes to on the host.
    const HOST_TIMERS: [(TimerId, TimerTick); 50] = [
        (SNAP_CHIP_TIMER, TimerTick::SnapChip),
        (CLICK_CHECK_TIMER, TimerTick::ClickCheck),
        (OVERLAY_TIP_TIMER, TimerTick::OverlayTip),
        (OVERLAY_CUE_TIMER, TimerTick::OverlayCue),
        (COPIED_FLASH_TIMER, TimerTick::CopiedFlash),
        (GRAB_DEADLINE_TIMER, TimerTick::GrabDeadline),
        (BAND_CHECK_TIMER, TimerTick::BandCheck),
        (RESTORE_CHECK_TIMER, TimerTick::RestoreCheck),
        (SUBMENU_HOVER_TIMER, TimerTick::Surface(SurfaceTick::SubmenuHover)),
        (TRAY_MENU_TIMER, TimerTick::Surface(SurfaceTick::TrayMenu)),
        (CARD_FADED_TIMER, TimerTick::Surface(SurfaceTick::CardFaded)),
        (TRAY_DRAG_REST_TIMER, TimerTick::Surface(SurfaceTick::TrayDragRest)),
        (BALLOON_TIMER, TimerTick::Surface(SurfaceTick::Balloon)),
        (ACCOUNT_NAME_TIMER, TimerTick::Surface(SurfaceTick::AccountName)),
        (HOVER_CARD_TIMER, TimerTick::Surface(SurfaceTick::HoverCard)),
        (TRAY_BLINK_TIMER, TimerTick::Surface(SurfaceTick::TrayBlink)),
        (CLOCK_TIMER, TimerTick::Clock),
        (SHELL_RENEWAL_RETRY_TIMER, TimerTick::ShellRenewalRetry),
        (TOPOLOGY_SETTLE_TIMER, TimerTick::TopologySettled),
        (RENDER_RECOVERY_TIMER, TimerTick::RenderRecovery),
        (EXIT_TIMER, TimerTick::Exit),
        (START_DEADLINE_TIMER, TimerTick::StartDeadline),
        (APPS_SETTLE_TIMER, TimerTick::AppsSettled),
        (ROUTINE_TIMER, TimerTick::Routine),
        (WINDOW_FACTS_TIMER, TimerTick::WindowFacts),
        (ARRANGER_WATCHDOG_TIMER, TimerTick::ArrangerWatchdog),
        (FLYOUT_DEADLINE_TIMER, TimerTick::FlyoutDeadline),
        (LABEL_TIMER, TimerTick::Label),
        (FACTS_RETRY_TIMER, TimerTick::FactsRetry),
        (STARTING_TIMER, TimerTick::Starting),
        (REQUEST_ANSWER_TIMER, TimerTick::RequestAnswer),
        (SETTLE_TIMER, TimerTick::Settle),
        (PREVIEW_SHOW_TIMER, TimerTick::PreviewShow),
        (PREVIEW_HIDE_TIMER, TimerTick::PreviewHide),
        (FLYOUT_MOTION_TIMER, TimerTick::FlyoutMotion),
        (DRAG_FLIGHT_TIMER, TimerTick::DragFlight),
        (DRAG_DWELL_TIMER, TimerTick::DragDwell),
        (OUTLINE_TIMER, TimerTick::Outline),
        (SHORTCUT_CAPTURE_TIMER, TimerTick::ShortcutCapture),
        (SETTINGS_STATUS_TIMER, TimerTick::SettingsStatus),
        (HOTKEY_RETRY_TIMER, TimerTick::HotkeyRetry),
        (IDENTIFY_TIMER, TimerTick::Identify),
        (NOTICE_TIMER, TimerTick::Notice),
        (KEEP_REVERT_TIMER, TimerTick::KeepOrRevert),
        (MOVE_BAR_TIMER, TimerTick::MoveBar),
        (HIVE_SETTLE_TIMER, TimerTick::HiveSettle),
        (DRAG_MERGE_TIMER, TimerTick::DragMerge),
        (WATCH_TIMER, TimerTick::Watch),
        (CALENDAR_RETRY_TIMER, TimerTick::CalendarRetry),
        (VOLUME_CHIP_TIMER, TimerTick::VolumeChip),
    ];

    #[test]
    fn the_clock_timer_on_the_host_is_a_clock_tick() {
        assert_eq!(route_timer_tick(true, CLOCK_TIMER), TimerTick::Clock);
    }

    #[test]
    fn every_host_timer_routes_to_its_own_work() {
        for (timer, tick) in HOST_TIMERS {
            assert_eq!(route_timer_tick(true, timer), tick);
        }
    }

    #[test]
    fn a_host_timer_id_on_another_window_is_ignored() {
        for (timer, _) in HOST_TIMERS {
            assert_eq!(route_timer_tick(false, timer), TimerTick::Unrecognized);
        }
    }

    #[test]
    fn an_unknown_id_on_the_host_is_ignored() {
        let highest = HOST_TIMERS
            .iter()
            .map(|(timer, _)| timer.0)
            .max()
            .unwrap_or(0);
        let unknown = TimerId(highest + 1);
        assert_eq!(route_timer_tick(true, unknown), TimerTick::Unrecognized);
    }
}
