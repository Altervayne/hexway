//! Which files on the shelf run something when they are opened. Those ask for
//! trust before they first run, as a tile or a pin of one does; a document or
//! a folder opens as in File Explorer. A file's ending decides, read as
//! Windows reads it: dots and spaces at its end count for nothing. It is one
//! listed here or one Windows itself calls dangerous, which the caller asks.

// -- Std Imports --
use std::path::Path;

// -- Crate Imports --
use crate::config::start::TileTarget;
use crate::config::trust::fingerprint_of;
use crate::sha256::sha256_hex;

/// The record of a file that runs something: it opens once that is trusted.
const RECORD_PREFIX: &str = "shelf.";
/// The record of any other.
const DOCUMENT_PREFIX: &str = "shelf_document.";
/// How much of a path's hash names its record.
const RECORD_DIGITS: usize = 16;

/// The endings of programs, scripts, installers, shortcuts, disk images and
/// settings files that act when they are opened.
const RUNS: [&str; 88] = [
    "ade", "adp", "ahk", "app", "appinstaller", "application", "appref-ms", "appx", "appxbundle", "bat", "chm", "cmd", "com",
    "cpl", "deskthemepack", "diagcab", "diagpkg", "exe", "gadget", "hlp", "hta", "img", "inf", "ins", "iso", "isp", "jar",
    "jnlp", "js", "jse", "library-ms", "lnk", "mde", "msc", "msh", "msh1", "msh1xml", "msh2", "msh2xml", "mshxml", "msi",
    "msix", "msixbundle", "msp", "mst", "msu", "pif", "pl", "ps1", "ps1xml", "ps2", "ps2xml", "psc1", "psc2", "psd1", "psm1",
    "py", "pyc", "pyw", "pyz", "rb", "rdp", "reg", "scf", "scr", "sct", "search-ms", "searchconnector-ms", "settingcontent-ms",
    "sh", "shb", "shs", "theme", "themepack", "url", "vb", "vbe", "vbs", "vhd", "vhdx", "website", "ws", "wsb", "wsc", "wsf",
    "wsh", "xbap", "xll",
];

/// The ending of the file name in `path` in lower case, without its dot.
pub fn name_ending(path: &Path) -> Option<String> {
    let name = path.file_name()?.to_string_lossy();
    name.trim_end_matches(['.', ' ']).rsplit_once('.').map(|(_, ending)| ending.to_ascii_lowercase())
}

/// Whether opening `path` runs something, by the endings listed here.
pub fn runs_something(path: &Path) -> bool {
    name_ending(path).is_some_and(|ending| RUNS.contains(&ending.as_str()))
}

/// The record the file at `path` opens from, which its trust is kept under;
/// `dangerous` is whether Windows calls its ending so.
pub fn shelf_record(path: &Path, dangerous: bool) -> String {
    let prefix = if dangerous || runs_something(path) { RECORD_PREFIX } else { DOCUMENT_PREFIX };
    let hash = sha256_hex(path.to_string_lossy().to_lowercase().as_bytes());
    format!("{prefix}{}", &hash[..RECORD_DIGITS])
}

/// Whether `record` is that of a file on the shelf, whose path is meant as it
/// is written: nothing in it is a variable.
pub fn is_shelf_record(record: &str) -> bool {
    record.starts_with(RECORD_PREFIX) || record.starts_with(DOCUMENT_PREFIX)
}

/// The record and the fingerprint opening `target` from the shelf needs
/// trusted, when `record` or its ending says it runs something and `trusted`
/// does not trust it yet.
pub fn untrusted_shelf_file(record: &str, target: &TileTarget, trusted: &dyn Fn(&str, &str) -> bool) -> Option<(String, String)> {
    let TileTarget::Path(path) = target else {
        return None;
    };
    if !record.starts_with(RECORD_PREFIX) && !runs_something(Path::new(path)) {
        return None;
    }
    let fingerprint = fingerprint_of(&["[shelf]\n".to_owned(), format!("open={path}\n")]);
    (!trusted(record, &fingerprint)).then(|| (record.to_owned(), fingerprint))
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::{RUNS, is_shelf_record, runs_something, shelf_record, untrusted_shelf_file};
    use crate::config::TileTarget;
    use std::path::Path;

    #[test]
    fn a_program_is_known_by_its_last_ending_however_it_is_written() {
        assert!(RUNS.windows(2).all(|pair| pair[0] < pair[1]), "in order, none twice");
        for name in ["a.exe", "a.EXE", "invoice.pdf.scr", "a.bat.", "a.cmd . ", "\u{202E}fdp.exe", "run.ps1", "Notes.lnk"] {
            assert!(runs_something(&Path::new(r"C:\s").join(name)), "{name}");
        }
        let without_asking = [
            "msu", "wsb", "xll", "rdp", "ahk", "sh", "wsc", "msh1xml", "msh2xml", "mshxml", "ps2xml", "psc2", "iso", "img", "vhd", "vhdx",
            "library-ms", "searchconnector-ms", "website", "theme", "themepack", "deskthemepack", "diagpkg", "xbap", "ade", "adp",
        ];
        for ending in without_asking {
            assert!(RUNS.contains(&ending), "{ending}");
        }
        for name in ["a.pdf", "exe", "a.exe.txt", ".exe.docx", "folder", "a.", "photo.png"] {
            assert!(!runs_something(&Path::new(r"C:\s").join(name)), "{name}");
        }
    }

    #[test]
    fn a_program_asks_until_it_is_trusted_and_a_document_never_does() {
        let program = TileTarget::Path(r"C:\s\a.exe".to_owned());
        let record = shelf_record(Path::new(r"C:\s\a.exe"), false);
        assert_eq!(record, shelf_record(Path::new(r"c:\S\A.EXE"), true));
        let (asked, fingerprint) = untrusted_shelf_file(&record, &program, &|_, _| false).expect("it asks");
        assert_eq!((asked.as_str(), fingerprint.len()), (record.as_str(), 64));
        let trusted = |name: &str, seen: &str| name == record && seen == fingerprint;
        assert_eq!(untrusted_shelf_file(&record, &program, &trusted), None);
        let document = TileTarget::Path(r"C:\s\a.pdf".to_owned());
        let (plain, dangerous) = [false, true].map(|dangerous| shelf_record(Path::new(r"C:\s\a.pdf"), dangerous)).into();
        assert!(is_shelf_record(&plain) && is_shelf_record(&dangerous) && !is_shelf_record("tile.shelf"));
        assert_eq!(untrusted_shelf_file(&plain, &document, &|_, _| false), None);
        assert!(untrusted_shelf_file(&dangerous, &document, &|_, _| false).is_some(), "Windows alone saying so is enough");
        assert!(untrusted_shelf_file(&plain, &program, &|_, _| false).is_some(), "a program asks from any record");
    }

    #[test]
    fn a_variable_in_a_path_is_the_file_s_own_name() {
        let named = |path: &str| {
            let target = TileTarget::Path(path.to_owned());
            untrusted_shelf_file(&shelf_record(Path::new(path), false), &target, &|_, _| false).expect("it asks").1
        };
        assert_ne!(named(r"%SystemRoot%\a.exe"), named(&crate::config::expand_environment_variables(r"%SystemRoot%\a.exe")));
    }
}
