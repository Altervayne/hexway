//! What a host timer's tick and a system event do. The message loop's handler
//! hands both here, so a new one never grows the routing by window. A module's
//! own program reads its allow-list first (`standalone::module_event`).

// -- Crate Imports --
use super::AppState;
use super::settings_lifecycle::SettingsOpening;
use super::calendar::clock_reading;
use super::timers::tool_timers::ToolTick;
use super::timers::{START_DEADLINE_TIMER, TimerTick, surface_timers::SurfaceTick};
use crate::app::standalone::{ModuleEvent, module_event};
use crate::platform::{BandCause, SystemEvent};

impl AppState {
    /// Do what a tick of one of the host's timers asks.
    pub(super) fn run_timer_tick(&mut self, tick: TimerTick) {
        // Quitting once a recording's file is saved, only its timer runs.
        if !self.screen_tool.runs_tick(tick) {
            return;
        }
        match tick {
            // A module's own program has no bar, no status and no takeover:
            // its clock only asks whether it is done, and says a recording
            // runs for a setup to read.
            TimerTick::Clock if self.role.is_module() => {
                self.mark_busy_for_setup();
                self.end_module_when_idle();
            }
            TimerTick::Clock => {
                // A bar repaints when the time it shows changed, or when its last frame failed. One whose
                // first frame failed is hidden and gets no paints: it draws here, and shows once one succeeds.
                let reading = clock_reading();
                self.calendar_moment_ticked();
                self.tick_status();
                self.retry_failed_panels();
                self.tick_takeover();
                self.tick_hexboard();
                self.click_net_tick();
                self.tick_side_button();
                self.mark_busy_for_setup();
                self.tick_update_work();
                self.release_overdue_app_icons();
                self.tick_icon_rechecks();
                self.tick_start_badges(reading.second);
                for index in 0..self.bars.len() {
                    let changed = self.bars[index].bar.on_clock_tick(reading);
                    if !self.bars[index].shown {
                        self.draw_bar_now(index);
                    } else if changed || self.bars[index].repaint_owed {
                        self.bars[index].handle.invalidate_all();
                    }
                }
            }
            TimerTick::ShellRenewalRetry => self.retry_shell_renewal(),
            TimerTick::TopologySettled => self.finish_topology_settle(),
            TimerTick::RenderRecovery => self.recover_render_device(),
            TimerTick::Exit => self.on_exit_timer(),
            TimerTick::StartDeadline => {
                self.host.handle().stop_timer(START_DEADLINE_TIMER);
                self.on_start_deadline();
            }
            TimerTick::AppsSettled => self.on_apps_settled(),
            TimerTick::Routine => {
                self.on_routine_timer();
                self.deliver_held_line();
            }
            TimerTick::WindowFacts => self.on_window_facts_wait_ended(),
            TimerTick::ArrangerWatchdog => self.on_arranger_watchdog(),
            TimerTick::FlyoutDeadline => self.on_flyout_deadline(),
            TimerTick::Label => self.on_label_timer(),
            TimerTick::FactsRetry => self.on_facts_retry(),
            TimerTick::Starting => self.on_starting_timer(),
            TimerTick::RequestAnswer => self.on_request_answer_timer(),
            TimerTick::Settle => self.on_settle_timer(),
            TimerTick::HiveSettle => self.on_hive_settle_timer(),
            TimerTick::DragMerge => self.on_drag_merge_timer(),
            TimerTick::Watch => self.on_watch_timer(),
            TimerTick::CalendarRetry => self.on_agenda_retry(),
            TimerTick::VolumeChip => self.on_volume_chip_timer(),
            TimerTick::BandCheck => self.on_band_check_timer(),
            TimerTick::BandRepair => self.on_band_repair_timer(),
            TimerTick::RestoreCheck => self.on_restore_check_timer(),
            TimerTick::Tool(tick) => self.run_tool_tick(tick),
            TimerTick::ClickCheck => self.on_click_check_timer(),
            TimerTick::Surface(tick) => self.run_surface_tick(tick),
            TimerTick::PreviewShow => self.on_preview_show_timer(),
            TimerTick::PreviewHide => self.on_preview_hide_timer(),
            TimerTick::FlyoutMotion => self.on_flyout_motion_timer(),
            TimerTick::DragFlight => self.on_drag_flight_timer(),
            TimerTick::DragDwell => self.on_drag_dwell_timer(),
            TimerTick::Outline => self.on_outline_timer(),
            TimerTick::ShortcutCapture => self.on_shortcut_capture_timeout(),
            TimerTick::SettingsStatus => self.on_settings_status_timer(),
            TimerTick::HotkeyRetry => self.on_hotkey_retry(),
            TimerTick::Identify => self.on_identify_timer(),
            TimerTick::Notice => self.on_notice_timer(),
            TimerTick::KeepOrRevert => self.on_guard_timer(),
            TimerTick::MoveBar => self.on_move_bar_timer(),
            TimerTick::CopiedFlash => self.on_copied_flash_timer(),
            TimerTick::ConverterTip => self.on_converter_tip_timer(),
            TimerTick::ConverterJump => self.on_converter_jump_timer(),
            TimerTick::PrintScreenRetry => self.on_print_screen_retry(),
            TimerTick::EditorTip => self.on_editor_tip_timer(),
            TimerTick::Unrecognized => {}
        }
    }

    /// Do what a tick of a screen tool's timers asks.
    fn run_tool_tick(&mut self, tick: ToolTick) {
        match tick {
            ToolTick::GrabDeadline => self.on_grab_deadline(),
            ToolTick::OverlayTip => self.on_overlay_tip_timer(),
            ToolTick::OverlayCue => self.on_overlay_cue_timer(),
            ToolTick::SnapChip => self.on_snap_chip_timer(),
            ToolTick::Recording => self.on_recording_timer(),
            ToolTick::HistoryUndo => self.on_history_undo_tick(),
            ToolTick::ClipboardSave => self.on_clipboard_save_timer(),
            ToolTick::ClipboardPaste => self.on_clipboard_paste_timer(),
            ToolTick::ClipboardBoard => self.on_board_step(),
        }
    }

    /// Do what a tick of the hover card's or the tray's own timers asks.
    fn run_surface_tick(&mut self, tick: SurfaceTick) {
        match tick {
            SurfaceTick::HoverCard => self.on_hover_card_timer(),
            SurfaceTick::TrayBlink => self.on_tray_blink_timer(),
            SurfaceTick::CardFaded => self.on_hover_card_faded(),
            SurfaceTick::Balloon => self.on_balloon_timer(),
            SurfaceTick::TrayDragRest => self.on_tray_drag_rest(),
            SurfaceTick::AccountName => self.on_account_name_waited(),
            SurfaceTick::TrayMenu => self.on_face_menu_timer(),
            SurfaceTick::SubmenuHover => self.on_submenu_hover_timer(),
            SurfaceTick::IconPack => self.drain_icons(),
            SurfaceTick::Peek => self.on_peek_timer(),
            SurfaceTick::BarRetry => self.on_bar_retry_timer(),
            SurfaceTick::Glass => self.on_glass_timer(),
            SurfaceTick::Update => self.on_update_timer(),
            SurfaceTick::Language => self.on_language_timer(),
        }
    }

    /// Do what a system event asks; a module's own program does only what its allow-list keeps.
    pub(super) fn run_system_event(&mut self, event: SystemEvent) {
        // Quitting once a recording is saved, only the recorders and Setup's ask are heard.
        if !self.screen_tool.hears_event(event) {
            return;
        }
        if self.role.is_module() {
            match module_event(event) {
                ModuleEvent::Run => {}
                ModuleEvent::ScreensChanged => return self.screen_tool_screens_changed(),
                // A recording's file is finished first, as in Hexway.
                ModuleEvent::End => return self.quit_module_for_setup(),
                ModuleEvent::Ignore => return,
            }
        }
        self.hear_glass(event);
        match event {
            SystemEvent::GlassSignalsChanged | SystemEvent::FrameComposed => {}
            SystemEvent::ShellRestarted => self.renew_after_shell_restart(),
            SystemEvent::DisplayChanged => {
                self.screen_tool_screens_changed();
                self.begin_topology_settle();
                self.read_presenting();
            }
            SystemEvent::WatchedFilesChanged => self.on_watched_files_changed(),
            SystemEvent::SettingsSaveFinished => self.on_settings_save_finished(),
            SystemEvent::WorkResultsReady => self.drain_work_results(),
            SystemEvent::StartHotkeyPressed => self.on_start_hotkey(),
            SystemEvent::MotionSettingChanged => self.read_motion_settings(),
            SystemEvent::PopupDeactivated => self.on_start_deactivated(),
            SystemEvent::AppsFolderChanged => self.on_apps_folder_changed(),
            SystemEvent::WindowsChanged => {
                self.on_windows_changed();
                self.docks_saw_windows();
                self.own_window_took_front();
            }
            SystemEvent::WindowsPlaced => self.on_windows_placed(),
            SystemEvent::FlyoutDeactivated => {
                self.on_flyout_deactivated();
                self.on_status_deactivated();
                self.on_shelf_activation();
                self.on_key_holder_activation();
            }
            SystemEvent::BarActivatedUnasked => self.focus_back_to_app(),
            SystemEvent::HotkeyPressed => {
                self.on_numbered_hotkeys();
                self.on_print_screen_key();
            }
            SystemEvent::DragHovered => self.on_drag_hovered(),
            SystemEvent::SettingsRequested => self.open_settings(SettingsOpening::Requested),
            SystemEvent::SettingsActivationChanged => self.on_settings_activation_changed(),
            SystemEvent::SettingsMoved => {
                self.on_settings_moved();
                self.weigh_docks();
            }
            SystemEvent::FullscreenChanged => {
                self.follow_fullscreen(BandCause::FullscreenChanged);
                self.read_presenting();
            }
            SystemEvent::InputLanguageChanged => self.on_language_notice(),
            SystemEvent::TrayChanged => self.on_tray_changed(),
            SystemEvent::TaskbarShown => self.on_taskbar_shown(),
            SystemEvent::GuardianEnded => self.on_guardian_ended(),
            SystemEvent::HoldGivenBack => self.on_hold_given_back(),
            SystemEvent::RecordFolderChanged => self.on_record_folder_changed(),
            SystemEvent::AppbarLayout => {
                self.on_appbar_layout();
                self.follow_dock_ground();
            }
            SystemEvent::TimeChanged => self.on_time_changed(),
            SystemEvent::CalendarFolderChanged => self.on_calendar_folder_changed(),
            SystemEvent::StatusChanged => self.on_status_changed(),
            SystemEvent::PowerChanged => self.on_power_changed(),
            SystemEvent::Resumed => {
                self.on_resumed();
                self.on_life_event(event);
                self.on_hexboard_resumed();
                self.weigh_docks();
            }
            SystemEvent::SessionLocked | SystemEvent::SessionUnlocked | SystemEvent::Suspending => {
                self.close_ring();
                self.close_board(true);
                self.forget_waiting_menu();
                self.end_key_stop(true);
                self.stop_shelf_drag();
                self.on_life_event(event);
                self.weigh_docks();
            }
            SystemEvent::EscapePressed => {
                if !self.escape_screen_tool() && !self.cancel_button_drag() && !self.cancel_tray_drag() {
                    self.on_move_bar_escape();
                }
            }
            SystemEvent::WinChordPressed => self.on_win_chords(),
            SystemEvent::WinKeyHookBack => self.on_win_key_hook_back(),
            SystemEvent::WinKeyHookGone => self.on_win_key_hook_gone(),
            SystemEvent::PrintScreenOptionChanged => self.sync_print_screen_key(),
            SystemEvent::ModuleOpenRequested => self.on_module_verbs(),
            SystemEvent::ColourSetChanged => self.on_colour_set_changed(),
            SystemEvent::PlayerFrameReady => self.on_player_frame_ready(),
            SystemEvent::RingInput => self.on_ring_input(),
            SystemEvent::ClipboardCaptured => self.on_clipboard_captured(),
            SystemEvent::PresentingRead => self.on_presenting_read(),
            SystemEvent::ClipboardWritten => self.on_clipboard_written(),
            SystemEvent::QuitForSetup => self.quit_for_setup(),
        }
    }
}
