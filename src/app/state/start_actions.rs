//! What Start shows, built from the settings at each open: the layout (pages,
//! tiles, the `config.ini` launchers, the seed on a first run), its look, and
//! the actions results offer, and the zones and regional format that date and
//! time answers read. Some actions follow the state they act on: Quiet mode
//! and Focus are named by whether they run, the tray's panel and each of its
//! icons show only while Hexway holds the tray, and "Bring back the Windows
//! taskbar" only while Hexway holds its place, where "Replace the Windows
//! taskbar" opens the settings page otherwise. The clipboard history says how
//! it stands, and is paused or resumed while it records.

// -- Std Imports --
use std::rc::Rc;

// -- Crate Imports --
use super::AppState;
use crate::config::{ModuleSet, SettingKey, resolve_start_layout};
use crate::locale::Catalog;
use crate::platform::{WindowsZones, enumerate_monitors, regional_format};
use crate::ui::copy::{
    BRING_BACK_TASKBAR_ACTION, FOCUS_END_ACTION, FOCUS_START_ACTION, PAUSE_CLIPBOARD_ACTION, QUICK_ACTIONS, QUIET_TURN_OFF_ACTION,
    QUIET_TURN_ON_ACTION, REPLACE_TASKBAR_ACTION, RESUME_CLIPBOARD_ACTION, found_by_words,
};
use crate::ui::{AnswerSources, QuickAction, StartActionEntry, StartContent};

impl AppState {
    /// Start's content for an open.
    pub(super) fn start_content(&self) -> StartContent {
        let effective = &self.settings.effective;
        // The value saved from Start applies at once; the effective settings
        // catch up at the next resolve.
        let lock_layout_in_config = effective.is_locked(SettingKey::StartLockLayout);
        let saved_lock = self.settings.session.store().look().start_lock_layout;
        let lock_layout = if lock_layout_in_config {
            effective.start_lock_layout
        } else {
            saved_lock.unwrap_or(false)
        };
        StartContent {
            catalog: self.catalog(),
            layout: resolve_start_layout(
                self.settings.session.store().start(),
                &effective.launcher.entries,
            ),
            actions: build_start_actions(self.catalog(), &self.start_offers()),
            style: effective.look.start_style,
            side: effective.start_side,
            lock_layout,
            lock_layout_in_config,
            commands: self.command_content(),
            windows: self.start_windows(),
            answer_sources: AnswerSources {
                zones: Rc::new(WindowsZones),
                region: regional_format(),
            },
            account: self.account_view(),
        }
    }
}

/// What Start says of the clipboard history.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(super) struct BoardOffer {
    /// How it stands, under "Clipboard history" when that opens Hexboard.
    pub(super) note: Option<String>,
    /// Its pause or its resume, while it records.
    pub(super) act: Option<QuickAction>,
}

/// What the state-bound actions in Start's results follow.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(super) struct StartOffers {
    pub(super) tray_held: bool,
    /// Hexway holds the Windows taskbar's place, on trial or kept.
    pub(super) taskbar_held: bool,
    pub(super) quiet_on: bool,
    pub(super) focus_on: bool,
    /// Each tray icon's id and its tooltip's first line.
    pub(super) tray_icons: Vec<(u64, String)>,
    /// The modules not added: nothing of theirs is offered.
    pub(super) not_added: ModuleSet,
    /// How many screens are connected: capturing all of them together is
    /// offered with two or more.
    pub(super) screens: usize,
    pub(super) board: BoardOffer,
}

impl AppState {
    /// What Start's state-bound actions follow now.
    fn start_offers(&self) -> StartOffers {
        let (quiet_on, focus_on) = self.status.quiet.running(super::status::now_utc());
        StartOffers {
            tray_held: self.tray.role.holds(),
            taskbar_held: self.takeover.phase.holds(),
            quiet_on,
            focus_on,
            tray_icons: self.tray_icon_names(),
            board: if self.hexboard.is_added() { self.board_offer() } else { BoardOffer::default() },
            not_added: self.modules.others(),
            screens: enumerate_monitors().map_or(1, |monitors| monitors.len()),
        }
    }
}

/// The actions results offer, in the order they rank among equals; those
/// bound to a state as `offers` says.
pub(super) fn build_start_actions(catalog: &Catalog, offers: &StartOffers) -> Vec<StartActionEntry> {
    let entry = |label: String, action| StartActionEntry {
        label,
        action,
        confirm: None,
        keywords: String::new(),
        note: None,
    };
    let mut actions: Vec<StartActionEntry> = QUICK_ACTIONS
        .iter()
        .filter(|copy| copy.action.needs().met(offers.not_added))
        .filter(|copy| offers.tray_held || copy.action != QuickAction::TrayIcons)
        .filter(|copy| offers.screens > 1 || copy.action != QuickAction::SnipAllScreens)
        .map(|copy| StartActionEntry {
            label: catalog.text(copy.name).to_owned(),
            action: copy.action,
            confirm: copy
                .question
                .map(|question| catalog.text(question).to_owned()),
            keywords: found_by_words(copy, catalog),
            note: offers.board.note.clone().filter(|_| copy.action == QuickAction::ClipboardHistory),
        })
        .collect();
    let quiet = if offers.quiet_on { QUIET_TURN_OFF_ACTION } else { QUIET_TURN_ON_ACTION };
    let focus = if offers.focus_on { FOCUS_END_ACTION } else { FOCUS_START_ACTION };
    let (taskbar, taskbar_action) = if offers.taskbar_held {
        (BRING_BACK_TASKBAR_ACTION, QuickAction::BringBackTaskbar)
    } else {
        (REPLACE_TASKBAR_ACTION, QuickAction::ReplaceTaskbar)
    };
    actions.push(entry(catalog.text(quiet).to_owned(), QuickAction::QuietMode));
    actions.push(entry(catalog.text(focus).to_owned(), QuickAction::FocusSession));
    actions.push(entry(catalog.text(taskbar).to_owned(), taskbar_action));
    if let Some(act) = offers.board.act {
        let name = if act == QuickAction::PauseClipboard { PAUSE_CLIPBOARD_ACTION } else { RESUME_CLIPBOARD_ACTION };
        actions.push(entry(catalog.text(name).to_owned(), act));
    }
    if offers.tray_held {
        let icons = offers.tray_icons.iter().filter(|(_, name)| !name.trim().is_empty());
        actions.extend(icons.map(|(id, name)| entry(name.clone(), QuickAction::TrayIcon(*id))));
    }
    actions
}
