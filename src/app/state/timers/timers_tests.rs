//! The timer routing: every host timer reaches its own work, and a host id on
//! another window, or an unknown id, is ignored.

#[cfg(test)]
mod tests {
    use crate::app::state::timers::{
        APPS_SETTLE_TIMER, ARRANGER_WATCHDOG_TIMER, BAND_CHECK_TIMER, BAND_REPAIR_TIMER, CALENDAR_RETRY_TIMER, CLICK_CHECK_TIMER, CLOCK_TIMER,
        CONVERTER_JUMP_TIMER, CONVERTER_TIP_TIMER, DRAG_DWELL_TIMER, EDITOR_TIP_TIMER,
        DRAG_FLIGHT_TIMER, DRAG_MERGE_TIMER, FACTS_RETRY_TIMER, FLYOUT_DEADLINE_TIMER, FLYOUT_MOTION_TIMER, GRAB_DEADLINE_TIMER,
        HIVE_SETTLE_TIMER, HOTKEY_RETRY_TIMER, IDENTIFY_TIMER, KEEP_REVERT_TIMER, LABEL_TIMER, MOVE_BAR_TIMER,
        NOTICE_TIMER, OUTLINE_TIMER, PRINT_SCREEN_RETRY_TIMER, COPIED_FLASH_TIMER, OVERLAY_CUE_TIMER, OVERLAY_TIP_TIMER, PREVIEW_HIDE_TIMER, PREVIEW_SHOW_TIMER, RENDER_RECOVERY_TIMER,
        REQUEST_ANSWER_TIMER, RESTORE_CHECK_TIMER, ROUTINE_TIMER, SETTINGS_STATUS_TIMER, SETTLE_TIMER, SNAP_CHIP_TIMER,
        SHELL_RENEWAL_RETRY_TIMER, SHORTCUT_CAPTURE_TIMER, EXIT_TIMER, START_DEADLINE_TIMER,
        STARTING_TIMER, TOPOLOGY_SETTLE_TIMER, TimerTick, VOLUME_CHIP_TIMER, WATCH_TIMER, WINDOW_FACTS_TIMER,
        route_timer_tick,
    };
    use crate::app::state::timers::surface_timers::{
        ACCOUNT_NAME_TIMER, BALLOON_TIMER, BAR_RETRY_TIMER, CARD_FADED_TIMER, GLASS_TIMER, HOVER_CARD_TIMER, ICON_PACK_TIMER, PEEK_TIMER, SurfaceTick, TRAY_BLINK_TIMER,
        TRAY_DRAG_REST_TIMER, SUBMENU_HOVER_TIMER, TRAY_MENU_TIMER, UPDATE_TIMER,
    };
    use crate::app::state::timers::tool_timers::{
        CLIPBOARD_BOARD_TIMER, CLIPBOARD_PASTE_TIMER, CLIPBOARD_SAVE_TIMER, HISTORY_UNDO_TIMER, RECORDING_TIMER, ToolTick,
    };
    use crate::platform::TimerId;

    /// Every timer id with the work it routes to on the host.
    const HOST_TIMERS: [(TimerId, TimerTick); 65] = [
        (UPDATE_TIMER, TimerTick::Surface(SurfaceTick::Update)),
        (GLASS_TIMER, TimerTick::Surface(SurfaceTick::Glass)),
        (PEEK_TIMER, TimerTick::Surface(SurfaceTick::Peek)),
        (BAR_RETRY_TIMER, TimerTick::Surface(SurfaceTick::BarRetry)),
        (ICON_PACK_TIMER, TimerTick::Surface(SurfaceTick::IconPack)),
        (HISTORY_UNDO_TIMER, TimerTick::Tool(ToolTick::HistoryUndo)),
        (CLIPBOARD_SAVE_TIMER, TimerTick::Tool(ToolTick::ClipboardSave)),
        (CLIPBOARD_PASTE_TIMER, TimerTick::Tool(ToolTick::ClipboardPaste)),
        (CLIPBOARD_BOARD_TIMER, TimerTick::Tool(ToolTick::ClipboardBoard)),
        (EDITOR_TIP_TIMER, TimerTick::EditorTip),
        (CONVERTER_TIP_TIMER, TimerTick::ConverterTip),
        (CONVERTER_JUMP_TIMER, TimerTick::ConverterJump),
        (SNAP_CHIP_TIMER, TimerTick::Tool(ToolTick::SnapChip)),
        (RECORDING_TIMER, TimerTick::Tool(ToolTick::Recording)),
        (CLICK_CHECK_TIMER, TimerTick::ClickCheck),
        (OVERLAY_TIP_TIMER, TimerTick::Tool(ToolTick::OverlayTip)),
        (OVERLAY_CUE_TIMER, TimerTick::Tool(ToolTick::OverlayCue)),
        (COPIED_FLASH_TIMER, TimerTick::CopiedFlash),
        (GRAB_DEADLINE_TIMER, TimerTick::Tool(ToolTick::GrabDeadline)),
        (BAND_CHECK_TIMER, TimerTick::BandCheck),
        (BAND_REPAIR_TIMER, TimerTick::BandRepair),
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
        (PRINT_SCREEN_RETRY_TIMER, TimerTick::PrintScreenRetry),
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

    /// Every number written as `TimerId(<digits>)` under the application's
    /// state, the private timers of other modules included.
    fn declared_ids() -> Vec<(usize, String)> {
        let directory = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("src/app/state");
        let mut files = Vec::new();
        crate::line_cap::rust_files_under(&directory, &mut files);
        let mut found = Vec::new();
        for path in files {
            let contents = std::fs::read_to_string(&path).expect("source file is readable");
            for piece in contents.split("TimerId(").skip(1) {
                let digits: String = piece.chars().take_while(char::is_ascii_digit).collect();
                if !digits.is_empty() && piece[digits.len()..].starts_with(')') {
                    found.push((digits.parse().expect("digits"), path.display().to_string()));
                }
            }
        }
        found
    }

    #[test]
    fn no_two_timers_of_the_application_share_an_id() {
        let declared = declared_ids();
        assert!(declared.len() > 50, "the scan found the timers");
        for (index, (id, path)) in declared.iter().enumerate() {
            let twin = declared[index + 1..].iter().find(|(other, _)| other == id);
            assert!(twin.is_none(), "timer {id} in {path} is also declared in {}", twin.map_or("", |(_, other)| other));
        }
        assert!(declared.iter().any(|(id, _)| *id == CONVERTER_TIP_TIMER.0), "the converter tip's timer is among them");
        // The private timers, handled by their own modules before the routing.
        for private in [65, 68, 69, 70, 71] {
            assert!(declared.iter().any(|(id, _)| *id == private), "private timer {private} is among them");
        }
    }

    #[test]
    fn an_unknown_id_on_the_host_is_ignored() {
        let highest = HOST_TIMERS
            .iter()
            .map(|(timer, _)| timer.0)
            .chain(declared_ids().into_iter().map(|(id, _)| id))
            .max()
            .unwrap_or(0);
        let unknown = TimerId(highest + 1);
        assert_eq!(route_timer_tick(true, unknown), TimerTick::Unrecognized);
    }
}
