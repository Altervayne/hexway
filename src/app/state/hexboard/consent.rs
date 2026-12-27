//! Whether the clipboard may be recorded here, besides what Hexboard's file
//! says. The file is the account's, so any copy of Hexway finds it: a yes
//! given to the install counts in the install alone. A copy that is no
//! install asks again, in its panel, and that answer holds until it closes and
//! is written nowhere. While Setup has not finished with the install nothing is
//! recorded. Without Hexboard nothing of it runs, whatever the file says.
//! Until the person has answered since Hexboard was added the panel asks, with
//! a history kept from before too; after a no it lists what is kept.
//! A yes counts only when the file was read after the record that lists
//! Hexboard, as Setup takes an old one back before it finishes the record:
//! where Hexway starts the file is read after, and a record read later is
//! followed only through `SettledRecord`, which reads the file itself.

// -- Crate Imports --
use super::answer_save::OwedAnswer;
use super::record_retry::RecordRetry;
use super::watch_host::HexboardSide;
use crate::app::module_presence::{InstalledModules, RecordHealth};
use crate::app::standalone::AppRole;
use crate::config::{HexboardKey, HexboardSettings, HistoryOpens, Module, StoreOperation};

/// Whether recording is allowed here. Only this file makes one.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(super) struct Consent(Standing);

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
enum Standing {
    /// What the file says is what the person said here.
    #[default]
    File,
    /// The file's answer was given to another copy, and none was given here yet.
    NotAsked,
    /// The person answered in this copy.
    Here { yes: bool },
    /// Setup has not finished with the install.
    SetupUnfinished,
    /// Hexboard is not added.
    NotAdded,
}

impl Standing {
    fn of(role: AppRole, installed: InstalledModules) -> Standing {
        if !role.modules(installed.set).has(Module::Hexboard) {
            return Standing::NotAdded;
        }
        match installed.health {
            RecordHealth::NoInstall => Standing::NotAsked,
            RecordHealth::UnderWay => Standing::SetupUnfinished,
            RecordHealth::Read | RecordHealth::Unreadable => Standing::File,
        }
    }
}

/// The install's record read again while Hexway runs, and, where it lets the
/// file's yes count, the file read after it.
pub(super) struct SettledRecord {
    /// `None` when either could not be read: nothing changes for it.
    standing: Option<Standing>,
    /// Setup is done with it, and it was read.
    pub(super) is_final: bool,
}

impl SettledRecord {
    /// `installed` was just read. `read_file` reads Hexboard's file from the
    /// disk, and says whether the store holds it.
    pub(super) fn after(installed: InstalledModules, read_file: impl FnOnce() -> bool) -> SettledRecord {
        let nothing = SettledRecord { standing: None, is_final: false };
        let is_final = match installed.health {
            RecordHealth::Read => true,
            RecordHealth::UnderWay => false,
            // An install does not become a copy while Hexway runs.
            RecordHealth::Unreadable | RecordHealth::NoInstall => return nothing,
        };
        let standing = Standing::of(AppRole::Hexway, installed);
        if standing == Standing::File && !read_file() {
            return nothing;
        }
        SettledRecord { standing: Some(standing), is_final }
    }
}

impl HexboardSide {
    /// Nothing runs yet; `installed` is what the install has.
    pub(in crate::app::state) fn starting(role: AppRole, installed: InstalledModules) -> HexboardSide {
        HexboardSide {
            consent: Consent(Standing::of(role, installed)),
            record: RecordRetry::after(role, installed.health),
            ..HexboardSide::default()
        }
    }

    /// Follow `record`. Returns whether Hexboard's standing changed.
    pub(super) fn follow_record(&mut self, record: &SettledRecord) -> bool {
        let before = self.consent;
        self.consent = record.standing.map_or(before, Consent);
        self.consent != before
    }

    pub(in crate::app::state) fn is_added(&self) -> bool {
        self.consent.0 != Standing::NotAdded
    }

    /// Whether what is copied is kept, a pause aside: the file says so where
    /// its yes counts, or the person did in this copy.
    pub(super) fn records(&self, settings: &HexboardSettings) -> bool {
        match self.consent.0 {
            Standing::File => settings.says_yes(),
            Standing::Here { yes } => yes,
            Standing::NotAsked | Standing::SetupUnfinished | Standing::NotAdded => false,
        }
    }

    /// Whether the panel asks before anything, even with a list to show.
    pub(super) fn asks_first(&self) -> bool {
        self.consent.0 == Standing::NotAsked
    }

    /// Whether an answer goes to Hexboard's file.
    pub(super) fn answers_in_file(&self) -> bool {
        self.consent.0 == Standing::File
    }

    /// Whether nothing is kept until Setup has finished.
    pub(super) fn waits_for_setup(&self) -> bool {
        self.consent.0 == Standing::SetupUnfinished
    }

    /// Whether the panel shows its ask under `settings`: nothing is recorded,
    /// and the person has not answered yet or asked for it again.
    pub(super) fn shows_ask(&self, settings: &HexboardSettings) -> bool {
        let answered = match self.consent.0 {
            Standing::File => settings.answered,
            Standing::Here { .. } => true,
            Standing::NotAsked => false,
            Standing::SetupUnfinished | Standing::NotAdded => return false,
        };
        !self.records(settings) && (!answered || self.board.asking)
    }

    /// Whether there is nothing to list, as far as is known.
    pub(super) fn keeps_nothing(&self) -> bool {
        match &self.model {
            Some(model) => model.listed.items().is_empty(),
            None => self.store.is_none(),
        }
    }

    /// The person answered whether copies are kept. Returns what the file is
    /// to say: the install's answer, and nothing in a copy, whose own is only
    /// remembered.
    pub(super) fn answer(&mut self, yes: bool) -> Vec<StoreOperation> {
        self.board.asking = false;
        match self.consent.0 {
            Standing::File => {
                // Win+V still waits for a save the answer before did not get.
                let mut owed = OwedAnswer::new(yes);
                owed.takes_win_v = self.answer_owed.is_some_and(|before| before.takes_win_v);
                self.answer_owed = Some(owed);
                vec![HexboardKey::Capture.operation(if yes { "true" } else { "false" }), HexboardKey::Answered.operation("true")]
            }
            Standing::NotAsked | Standing::Here { .. } => {
                self.consent = Consent(Standing::Here { yes });
                Vec::new()
            }
            Standing::SetupUnfinished | Standing::NotAdded => Vec::new(),
        }
    }

    /// Whether "Clipboard history" opens Hexboard's panel rather than
    /// Windows', as set in `opens`, with `folder` when there is one to keep
    /// the history in.
    pub(super) fn answers_history(&self, opens: HistoryOpens, folder: bool) -> bool {
        self.is_added() && folder && opens == HistoryOpens::Hexboard
    }
}
