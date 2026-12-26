//! The Windows account on the UI thread, memory only: read on the reads
//! worker at startup (every name step) and at each Start open (the local
//! steps, the picture's stamp, the policies, the power offer), never while
//! the person's own name or picture stands in for that half, and read as
//! soon as one goes back to the Windows account's. The name slot stays empty
//! until the name arrives; the user name shows once the lookup failed or 2 s
//! passed. A changed picture stamp asks for the picture again. Start, and the
//! settings window, are handed what shows.

// -- Crate Imports --
use super::AppState;
use super::imagery::Priority;
use super::imagery_work::{ImageryJob, ImageryResult, ImageryWork};
use super::setup::START_BUTTON_IMPORT;
use super::timers::surface_timers::{ACCOUNT_NAME_TIMER, ACCOUNT_NAME_WAIT};
use crate::app::account::{
    AccountAsk, AccountReading, PickerSteps, WindowsAccount, account_view, halves_to_read, merged_name, picture_after,
};
use crate::config::{SettingKey, Shown};
use crate::platform::{NameSteps, PictureStamp, pick_display_name, read_session_place};
use crate::render::DpiScale;
use crate::ui::{AVATAR_SIDE, AccountView};

/// The imagery job key the account's reads travel under.
const ACCOUNT_READ: u64 = 2;

/// What the application keeps of the Windows account. Memory only.
#[derive(Default)]
pub(super) struct AccountSide {
    windows: WindowsAccount,
    /// The picture's stamp at the last read: `None` before the first.
    stamp: Option<Option<PictureStamp>>,
    generation: u32,
    /// The name and the picture asked for and not answered yet.
    asked: (bool, bool),
    /// Every name step ran once: later reads take the local steps.
    startup_steps_ran: bool,
    /// The steps the account's picker made, while it is open.
    pub(super) picker: Option<PickerSteps>,
}

impl AccountSide {
    /// Nothing read yet; the user name kept for the fallback.
    pub(super) fn new() -> AccountSide {
        let user_name = std::env::var("USERNAME").ok();
        AccountSide {
            windows: WindowsAccount {
                user_name: pick_display_name([user_name]),
                ..WindowsAccount::default()
            },
            ..AccountSide::default()
        }
    }
}

impl AppState {
    /// Read what the settings show of the Windows account: by every name
    /// step the first time, by the local ones after.
    pub(super) fn read_account_at_startup(&mut self) {
        let effective = &self.settings.effective.account;
        let halves = (matches!(effective.name, Shown::Windows), matches!(effective.picture, Shown::Windows));
        self.read_account(halves);
    }

    /// Read the account again as Start opens: a change made in Windows
    /// Settings shows from this open on.
    pub(super) fn check_account(&mut self) {
        self.account.windows.place = read_session_place();
        self.read_account_at_startup();
        self.push_account_view();
    }

    /// Ask for the halves of the account (the name, the picture) `halves`
    /// names, the policies and the power offer with them.
    fn read_account(&mut self, (name, picture): (bool, bool)) {
        let steps = match self.account.startup_steps_ran {
            true => NameSteps::Local,
            false => NameSteps::Startup,
        };
        let side = DpiScale::from_dots_per_inch(self.start.dpi).logical_to_physical(AVATAR_SIDE).max(1) as u32;
        let ask = AccountAsk {
            name: name.then_some(steps),
            picture_side: picture.then_some(side),
        };
        self.account.startup_steps_ran |= name;
        self.account.asked.0 |= name;
        self.account.asked.1 |= picture;
        let job = ImageryJob {
            key: ACCOUNT_READ,
            work: ImageryWork::Account(ask),
        };
        let sent = self.workers.imagery.as_mut().is_some_and(|imagery| imagery.ask(job, Priority::Bar));
        let windows = &mut self.account.windows;
        let waiting = ask.name.is_some() && windows.name.is_none() && !windows.fallen_back;
        if !sent {
            windows.fallen_back |= ask.name.is_some();
            self.account.asked = (false, false);
        } else if waiting && self.host.handle().start_interval_timer(ACCOUNT_NAME_TIMER, ACCOUNT_NAME_WAIT).is_err() {
            windows.fallen_back = true;
        }
    }

    /// A read came back: a name read is kept until another replaces it, a
    /// changed picture is asked for again, and Start shows what changed.
    pub(super) fn on_account_read(&mut self, reading: AccountReading) {
        let side = &mut self.account;
        if let Some(name) = reading.name {
            side.asked.0 = false;
            side.windows.fallen_back |= name.is_none() && side.windows.name.is_none();
            side.windows.name = merged_name(side.windows.name.take(), name);
            self.host.handle().stop_timer(ACCOUNT_NAME_TIMER);
        }
        if let Some(stamp) = reading.picture {
            side.asked.1 = false;
            (side.windows.picture, side.generation) = picture_after(side.stamp.as_ref(), &stamp, side.generation);
            side.stamp = Some(stamp);
        }
        side.windows.policies = reading.policies;
        side.windows.power = reading.power;
        self.push_account_view();
    }

    /// The name did not come in 2 s: the user name shows until it does.
    pub(super) fn on_account_name_waited(&mut self) {
        self.host.handle().stop_timer(ACCOUNT_NAME_TIMER);
        if self.account.windows.name.is_none() {
            self.account.windows.fallen_back = true;
            self.push_account_view();
        }
    }

    /// What Start shows of the account now.
    pub(super) fn account_view(&self) -> AccountView {
        let effective = &self.settings.effective;
        let locks = (
            effective.is_locked(SettingKey::AccountAlias),
            effective.is_locked(SettingKey::AccountPicture),
        );
        account_view(&effective.account, &self.account.windows, locks)
    }

    /// Hand Start what shows of the account, drawing it again when that
    /// changed; a half that went back to the Windows account's and was never
    /// read is asked for now.
    pub(super) fn push_account_view(&mut self) {
        let missing = halves_to_read(&self.settings.effective.account, &self.account.windows, self.account.asked);
        if missing.0 || missing.1 {
            self.read_account(missing);
        }
        let view = self.account_view();
        if !self.start.start.set_account(view) {
            return;
        }
        if self.start.visible {
            self.start.handle.invalidate_all();
            self.arm_start_deadline(self.start.start.deadline());
            self.request_wanted_icons();
        }
        if self.settings_app.instance.is_some() {
            self.refresh_settings_window();
        }
    }

    /// An answer of the imagery worker that is not an icon's pixels.
    pub(super) fn on_imagery_answer(&mut self, key: u64, answer: ImageryResult) {
        match answer {
            ImageryResult::Imported(imported) if key == START_BUTTON_IMPORT => self.on_start_button_imported(imported),
            ImageryResult::Imported(imported) => self.on_picture_imported(imported),
            ImageryResult::Account(reading) => self.on_account_read(reading),
            ImageryResult::ProgramsRead => self.on_programs_read(),
            ImageryResult::PathsProbed(results) => self.ring_paths_probed(results),
            ImageryResult::FilesSeen(seen) => self.shelf_looked_at(seen),
            ImageryResult::EndingsRated(answers) => self.shelf_endings_rated(answers),
            ImageryResult::Pixels(_) => {}
        }
    }
}
