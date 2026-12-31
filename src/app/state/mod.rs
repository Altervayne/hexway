//! `AppState`: owns the live settings, render device, Start, workers, bars and the
//! hidden host window, and builds a bar on every screen the settings give one.
//! The struct is in `app_state`; each concern's methods in the files below.

// Submodules.
mod account;
mod account_edits;
mod actions;
mod app_menu;
mod app_state;
mod apps_list;
mod arranger;
mod arranger_notices;
mod bar_history;
mod bar_instance;
mod bar_build;
mod bar_frame;
mod bar_parts;
mod bar_press;
mod bar_reservation;
mod breath_timer;
mod glass;
mod group_timer;
mod builtin_runs;
mod bar_menu;
mod bar_other_buttons;
mod bar_plan;
mod bar_retry;
#[cfg(test)]
mod bar_plan_tests;
mod bar_resize;
mod bar_spec;
mod bar_stand;
#[cfg(test)]
mod bar_stand_tests;
mod calendar;
mod chip_dock_place;
mod chip_stack;
mod chip_place;
mod close_routing;
mod colour_follow;
mod command_content;
mod dock_step;
mod drag_hover;
mod drag_window;
mod event_handler;
mod flyout;
mod flyout_actions;
mod flyout_choices;
mod flyout_input;
mod held_ids;
mod hexboard;
mod hexpick_files;
mod history_edit;
mod history_edit_run;
mod hive_capture;
mod hive_capture_panel;
mod hive_extras;
mod hive_card;
mod hive_changes;
mod hive_hotkeys;
mod hive_menu;
mod hive_naming;
#[cfg(test)]
mod hive_naming_tests;
mod hive_outlines;
mod hive_progress;
mod hive_put_back;
mod hive_rebuild;
mod hive_rebuild_ask;
#[cfg(test)]
mod hive_rebuild_ask_tests;
mod hive_screens;
mod hive_state;
mod hive_switch;
mod hive_flyout_words;
mod hive_words;
mod hive_view;
mod hotkey_sync;
mod icon_trace;
mod imagery;
mod imagery_work;
mod language;
mod launch_serve;
mod launch_watch;
mod launches;
#[cfg(test)]
mod line_guard;
mod live_settings;
mod magnify;
mod metrics;
mod update;
mod update_work;
mod module_gate;
mod module_history;
mod own_window_entry;
mod palette_repaint;
mod own_window_keys;
mod own_places;
mod picture_words;
mod pictures;
mod placement;
mod placement_screens;
mod pop_out;
mod print_screen_key;
mod quit;
mod quit_stops;
#[cfg(test)]
mod quit_tests;
mod pointer_input;
mod preview_hold;
mod preview_surface;
mod preview_thumbnails;
mod previews;
#[cfg(test)]
mod previews_tests;
mod reconcile;
mod ring;
mod routines;
mod settings_effects;
mod render_recovery;
mod run_ask_rules;
mod run_asks;
#[cfg(test)]
mod run_asks_tests;
mod run_chip;
mod run_words;
mod runs;
mod screen_tool;
mod screens;
mod session_actions;
mod settings_commits;
mod settings_hotkeys;
mod settings_input;
mod settings_keys;
mod settings_instance;
mod settings_lifecycle;
mod settings_model;
mod settings_outcomes;
mod settings_panes;
mod settings_sources;
mod settings_surface;
mod settings_walk;
mod settings_window;
mod settings_windows;
mod setup;
mod shelf;
mod shell_restart;
mod shortcut_registry;
mod snap_editor;
mod start_actions;
#[cfg(test)]
mod start_actions_tests;
mod start_close;
#[cfg(test)]
mod start_close_tests;
mod start_edits;
mod start_exit_flags;
mod start_frame;
#[cfg(test)]
mod start_frame_tests;
mod start_glass;
mod start_hotkey;
mod start_icon_trim;
mod start_input;
mod start_instance;
mod start_lifecycle;
mod start_notch;
mod start_refit;
mod start_runs;
mod start_scale;
mod start_surface;
mod start_windows;
mod startup;
mod status;
mod surface_exit;
mod takeover;
mod tick_work;
mod timers;
mod topology;
mod tray;
mod undo_clock;
mod unmatched_monitors;
mod watch_menu;
mod watch_restart;
mod watches;
mod wide_rows;
mod window_click_check;
mod window_clicks;
mod window_facts;
mod window_launch;
mod window_order;
mod window_peek;
mod window_pins;
mod window_start_pin;
mod window_tracking;
mod win_key;
mod window_view;
mod work_drain;

// -- Crate Imports --
pub use app_state::AppState;

// Re-exported for `main` to load the settings into.
pub(super) use {apps_list::AppsWorker, arranger::Arranger, imagery::{IconCacheWorker, ImageryWorker}, launch_serve::Launcher};
pub use live_settings::StartupSettings;
pub(in crate::app) use icon_trace::{Milestone, milestone};
#[cfg(test)]
pub(in crate::app) use status::BLUETOOTH_QUIT_WAIT;
#[cfg(test)]
pub(crate) use flyout::{cascade_place::cascade_placement, leading_place::leading_placement};
pub(super) use {calendar::AgendaWorker, setup::{SetupIoWorker, SignInWorker}, status::{IndicatorsWorker, MediaWorker, NetworkWorker, SoundWorker}, window_facts::WindowFactsWorker, flyout::JumpLists, app_menu::AppMenusWorker};
