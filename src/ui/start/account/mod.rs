//! The person at the head of Start's side panel, as one control: the avatar
//! and the name the application hands Start (the alias, the Windows
//! account's name, or none while it is on its way or withheld), the menu it
//! opens downward with the identity rows and the session actions, the name
//! field in its place, the picker's Account subject, and the tips over a
//! trimmed name and a side panel item Windows turned off. Start never reads the account itself: it draws
//! what it is handed and asks the application for every change.

// Submodules.
mod account_field;
#[cfg(test)]
mod account_field_tests;
#[cfg(test)]
mod account_layout_tests;
#[cfg(test)]
mod account_tests;
#[cfg(test)]
mod search_account_tests;
pub(super) mod account_words;
mod account_keys;
mod account_menu;
mod account_tips;

pub(super) use account_menu::AccountRow;
pub(super) use account_tips::Tip;

// -- Crate Imports --
use super::Start;
use crate::config::{AccountLayout, AccountPicture, NotchSize};

/// Why a row Windows does not allow is off.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum OffReason {
    /// A policy, a setting, or safe mode.
    TurnedOff,
    RemoteSession,
    /// No sleep state at all.
    CannotSleep,
    /// Modern Standby: only the power button sleeps.
    PowerButtonSleeps,
}

/// The session actions a policy or the session itself turns off, and
/// Control Panel, which a policy can hide.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct SessionRows {
    pub switch_user: Option<OffReason>,
    pub lock: Option<OffReason>,
    pub sign_out: Option<OffReason>,
    pub control_panel: Option<OffReason>,
}

/// What the power menu offers besides Restart and Shut down.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct PowerRows {
    /// Sleep is always listed; off with its reason where it cannot run.
    pub sleep: Option<OffReason>,
    pub hibernate: bool,
}

/// What the avatar shows.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub enum AvatarPicture {
    /// The person glyph: no picture, one withheld, or one on its way.
    #[default]
    Glyph,
    /// The Windows account picture, decoded for the avatar's box; the
    /// generation changes with the picture.
    Windows { generation: u32 },
    /// The person's own picture.
    Own(AccountPicture),
}

/// The account as the application hands it to Start.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct AccountView {
    /// The name the side panel's head shows; `None` shows none.
    pub name: Option<String>,
    pub picture: AvatarPicture,
    /// The person's alias, for the name field and Letters; never the Windows
    /// name.
    pub alias: Option<String>,
    /// `config.ini` sets the name, or the picture: their rows are off.
    pub name_locked: bool,
    pub picture_locked: bool,
    pub sessions: SessionRows,
    pub power: PowerRows,
}

impl AccountView {
    /// The person picked a picture of their own.
    pub(super) fn own_picture(&self) -> bool {
        matches!(self.picture, AvatarPicture::Own(_))
    }
}

/// The account's state in Start.
#[derive(Debug, Default)]
pub(in crate::ui::start) struct AccountState {
    pub(in crate::ui::start) view: AccountView,
    /// The layout this open draws, after the bar and the screen have had
    /// their say.
    pub(in crate::ui::start) layout: AccountLayout,
    /// How large the notch's picture is, when the layout drawn is the notch.
    pub(in crate::ui::start) notch_size: NotchSize,
    /// The person's own picture could not be read at the last frame.
    pub(in crate::ui::start) picture_missing: bool,
    /// A tip on its way or showing.
    pub(in crate::ui::start) tip: Option<Tip>,
    /// The name field is being kept by a key other than Enter.
    pub(in crate::ui::start) kept_by_key: bool,
    /// The head trimmed the name at the last frame.
    pub(in crate::ui::start) name_trimmed: bool,
    /// The tip drawn at the last frame, laid out, and its panel.
    pub(in crate::ui::start) tip_drawn: Option<(crate::ui::hover_card::HoverCardLayout, crate::render::LogicalRect)>,
}

impl Start {
    /// The account as the application has it now. Reports whether anything
    /// Start shows changed.
    pub fn set_account(&mut self, view: AccountView) -> bool {
        if self.account.view == view {
            return false;
        }
        let power_rows = self.power_rows();
        self.account.view = view;
        if self.arrange.menu.as_ref().is_some_and(|menu| menu.is_account()) {
            self.refresh_account_menu();
        }
        if self.power_menu_open && self.power_rows() != power_rows {
            self.follow_power_rows();
        }
        self.follow_account_picture();
        self.motion.menu_repaint();
        true
    }

    /// Open the picker for the picture the head shows, as the account's
    /// menu does.
    pub fn pick_account_picture(&mut self) -> super::StartOutcome {
        self.open_account_picker()
    }

    /// The first two letters or digits of the alias: never of the Windows
    /// name, which they would spell.
    pub(super) fn alias_letters(&self) -> Option<String> {
        let letters: String = self
            .account
            .view
            .alias
            .as_deref()?
            .chars()
            .filter(|character| character.is_alphanumeric())
            .take(2)
            .collect();
        (!letters.is_empty()).then_some(letters)
    }
}
