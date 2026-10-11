//! The handover's file work, on the `setup-io` worker: `config.ini` renamed
//! aside once its step is saved, but only while it still holds the bytes the
//! handover was checked against, and renamed back first when the step is
//! undone. Neither ever replaces a file.

// -- Std Imports --
use std::io;
use std::path::{Path, PathBuf};

// -- Crate Imports --
use crate::config::{BEFORE_HANDOVER, dated_name, numbered_name};
use crate::platform::{MoveRefused, rename_keeping_others};

/// Rename `from` to `to` only while no file has that name, as the pictures
/// moved aside and back are: a taken name reads as `AlreadyExists`.
pub(super) fn rename_never_replacing(from: &Path, to: &Path) -> io::Result<()> {
    rename_keeping_others(from, to).map_err(|refused| match refused {
        MoveRefused::NameTaken => io::Error::from(io::ErrorKind::AlreadyExists),
        MoveRefused::Failed(_) => io::Error::other(refused.to_string()),
    })
}

/// Why `config.ini` was not renamed aside.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(in crate::app::state) enum HandoverMove {
    /// It changed since the handover was checked, or is gone.
    Changed,
    Refused(MoveRefused),
}

/// Rename `config` aside while it holds `expected`, never replacing a file:
/// the plain name, else the dated one, else a number after the date.
pub(in crate::app::state) fn rename_aside(
    config: &Path,
    expected: &[u8],
    seconds: u64,
) -> Result<PathBuf, HandoverMove> {
    match std::fs::read(config) {
        Ok(bytes) if bytes == expected => {}
        _ => return Err(HandoverMove::Changed),
    }
    let folder = config
        .parent()
        .ok_or(HandoverMove::Refused(MoveRefused::Failed(0)))?;
    let names = [BEFORE_HANDOVER.to_owned(), dated_name(seconds)]
        .into_iter()
        .chain((2..10).map(|number| numbered_name(seconds, number)));
    for name in names {
        let target = folder.join(name);
        match rename_keeping_others(config, &target) {
            Ok(()) => return Ok(target),
            Err(MoveRefused::NameTaken) => continue,
            Err(error) => return Err(HandoverMove::Refused(error)),
        }
    }
    Err(HandoverMove::Refused(MoveRefused::NameTaken))
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::{HandoverMove, rename_aside};

    #[test]
    fn a_changed_file_stays_and_a_taken_name_moves_on_to_the_next() {
        let folder = std::env::temp_dir().join(format!("hexway-handover-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&folder);
        std::fs::create_dir_all(&folder).expect("a scratch folder");
        let config = folder.join("config.ini");
        std::fs::write(&config, b"[look]\n").expect("written");
        let taken = folder.join("config.before-handover.ini");
        std::fs::write(&taken, b"kept").expect("written");
        assert_eq!(
            rename_aside(&config, b"[look]\nchanged\n", 0),
            Err(HandoverMove::Changed)
        );
        assert!(config.exists());
        let renamed = rename_aside(&config, b"[look]\n", 20_735 * 86_400).expect("renamed");
        assert_eq!(
            renamed.file_name().and_then(|name| name.to_str()),
            Some("config.before-handover-2026-10-09.ini")
        );
        assert_eq!(std::fs::read(&taken).expect("read"), b"kept");
        assert!(!config.exists());
        let _ = std::fs::remove_dir_all(&folder);
    }
}
