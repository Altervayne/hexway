//! The licence as Setup shows it before anything is installed: the text this
//! Setup carries, written into the temp folder under a name Windows opens as
//! text, and opened there.

// -- Std Imports --
use std::io::Error;
use std::path::{Path, PathBuf};

// -- Crate Imports --
use super::payload::licence_files;
use super::setup_report::SetupReport;
use crate::app::installer_window::open_outside;
use crate::config::LICENCE_FILE;

/// The name the text takes in the temp folder.
const PAGE_NAME: &str = "hexway-licence.txt";

/// Open the licence in the program that opens text; `report` hears why not.
pub(super) fn open_licence(report: &SetupReport) {
    match write_page(&std::env::temp_dir()) {
        Ok(page) => {
            let report = report.clone();
            open_outside(page.display().to_string(), move |line| report.note(line));
        }
        Err(error) => report.note(format!("hexway: the licence could not be written to be read: {error}")),
    }
}

/// The licence written into `folder`, over the one an earlier Setup left.
fn write_page(folder: &Path) -> Result<PathBuf, Error> {
    let licence = licence_files().iter().find(|file| file.name == LICENCE_FILE).ok_or(std::io::ErrorKind::NotFound)?;
    let page = folder.join(PAGE_NAME);
    std::fs::write(&page, licence.bytes)?;
    Ok(page)
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::write_page;
    use crate::app::uninstall::scratch_harness::ScratchFolder;

    #[test]
    fn the_page_is_the_licence_whole_and_written_again_over_an_older_one() {
        let scratch = ScratchFolder::new("setup_licence_page");
        std::fs::write(scratch.path.join(super::PAGE_NAME), "an older text").expect("scratch");
        let page = write_page(&scratch.path).expect("written");
        let text = std::fs::read_to_string(&page).expect("text");
        assert!(text.contains("GNU AFFERO GENERAL PUBLIC LICENSE") && !text.contains("an older text"));
        assert_eq!(page.extension().and_then(|extension| extension.to_str()), Some("txt"), "Windows opens it as text");
    }
}
