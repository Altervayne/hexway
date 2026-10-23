//! The Installed apps entry projected from the install record: the values
//! Windows shows and runs under `HKCU\...\Uninstall\Hexway`, written whole
//! by every install and never read back to decide anything.

// -- Std Imports --
use std::path::Path;

// -- Crate Imports --
use super::InstallRecord;
use crate::config::state_file::format_instant;

/// The argument that runs the uninstaller.
pub const UNINSTALL_ARGUMENT: &str = "--uninstall";

/// The argument that runs it with no window, keeping the settings.
pub const QUIET_ARGUMENT: &str = "--quiet";

/// The program the entry names.
pub const HEXWAY_PROGRAM: &str = "hexway.exe";

/// Hexway's shortcut in the Start menu's Programs folder.
pub const HEXWAY_SHORTCUT: &str = "Hexway.lnk";

/// One value of the entry.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum AppsEntryValue {
    Text(String),
    Number(u32),
}

/// The entry for `record`, installed in `folder` and taking `installed_bytes`
/// on disk, with `about`, the release's download page, as its link when the
/// release names one.
pub fn apps_entry_values(
    folder: &Path,
    record: &InstallRecord,
    installed_bytes: u64,
    about: Option<&str>,
) -> Vec<(&'static str, AppsEntryValue)> {
    let program = folder.join(HEXWAY_PROGRAM).to_string_lossy().into_owned();
    let text = |value: String| AppsEntryValue::Text(value);
    let kilobytes = u32::try_from(installed_bytes.div_ceil(1024)).unwrap_or(u32::MAX);
    let mut values = vec![
        ("DisplayName", text("Hexway".to_owned())),
        ("DisplayVersion", text(record.version.clone())),
        ("Publisher", text("Corridor Corporation".to_owned())),
        ("DisplayIcon", text(format!("{program},0"))),
        ("UninstallString", text(format!("\"{program}\" {UNINSTALL_ARGUMENT}"))),
        ("QuietUninstallString", text(format!("\"{program}\" {UNINSTALL_ARGUMENT} {QUIET_ARGUMENT}"))),
        ("InstallLocation", text(folder.to_string_lossy().into_owned())),
        ("EstimatedSize", AppsEntryValue::Number(kilobytes)),
        ("NoModify", AppsEntryValue::Number(1)),
        ("NoRepair", AppsEntryValue::Number(1)),
    ];
    if let Some(date) = record.installed_at.and_then(install_date) {
        values.push(("InstallDate", text(date)));
    }
    if let Some(about) = about.map(str::trim).filter(|about| !about.is_empty()) {
        values.push(("URLInfoAbout", text(about.to_owned())));
    }
    values
}

/// `instant` as the entry's `InstallDate` writes it: `YYYYMMDD`, UTC.
fn install_date(instant: i64) -> Option<String> {
    let written = format_instant(instant)?;
    Some(written.get(..10)?.replace('-', ""))
}
