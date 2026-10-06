//! The lines a refused or failed save prints. Each says what happened to the
//! change: it still applies until Hexway restarts, and the file on disk is left
//! as it was.

// -- Std Imports --
use std::fmt::{self, Display, Formatter};

// -- Crate Imports --
use super::save::{SaveFailed, SaveRefused, SaveStep};

// ############
// # Messages #
// ############

const CHANGES_LAST_UNTIL_RESTART: &str = "changes last until Hexway restarts";

impl Display for SaveRefused {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        match self {
            SaveRefused::FailedToLoad => write!(
                formatter,
                "hexway: settings.ini cannot be read, so Hexway does not save over it; changes \
                 last until it reads again or Hexway restarts"
            ),
            SaveRefused::ExtraByteOrderMark => write!(
                formatter,
                "hexway: settings.ini line 1 starts with an extra byte-order mark, which Hexway \
                 cannot write back, so it does not save (save the file as UTF-8 to drop the \
                 mark); {CHANGES_LAST_UNTIL_RESTART}"
            ),
            SaveRefused::UndecodableLines { line } => write!(
                formatter,
                "hexway: settings.ini is not saved while line {line} cannot be read (save the \
                 file as UTF-8); {CHANGES_LAST_UNTIL_RESTART}"
            ),
            SaveRefused::UnsupportedSchema { found } => write!(
                formatter,
                "hexway: settings.ini was saved by a newer Hexway (schema {found}); it is read \
                 but not saved; {CHANGES_LAST_UNTIL_RESTART}"
            ),
            SaveRefused::NoSettingsPath => write!(
                formatter,
                "hexway: %APPDATA% is unset, so Hexway has no settings file to save to; \
                 {CHANGES_LAST_UNTIL_RESTART}"
            ),
            SaveRefused::NoBackupLocation => write!(
                formatter,
                "hexway: %LOCALAPPDATA% is unset, so Hexway cannot keep a backup and does not \
                 save; {CHANGES_LAST_UNTIL_RESTART}"
            ),
            SaveRefused::ReadOnly => write!(
                formatter,
                "hexway: settings.ini is read-only, so Hexway does not save to it; \
                 {CHANGES_LAST_UNTIL_RESTART}"
            ),
        }
    }
}

impl Display for SaveStep {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        formatter.write_str(match self {
            SaveStep::ReadCurrent => "reading the current file",
            SaveStep::CreateFolder => "creating its folder",
            SaveStep::WriteTemporary => "writing the temporary file",
            SaveStep::ReadBack => "reading the temporary file back",
            SaveStep::Backup => "keeping a backup",
            SaveStep::Replace => "replacing the file",
        })
    }
}

impl Display for SaveFailed {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        match self {
            SaveFailed::Io { step, error } => write!(
                formatter,
                "hexway: settings.ini not saved ({step}: {error}); the previous file is \
                 unchanged; Hexway retries on the next change"
            ),
            SaveFailed::ReadBackMismatch => formatter.write_str(
                "hexway: settings.ini not saved: the written copy did not read back \
                 identically; the previous file is unchanged",
            ),
        }
    }
}

