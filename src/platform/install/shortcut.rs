//! Hexway's entry in the Windows Start menu: a shell link in the Start
//! menu's Programs folder naming the installed program, its folder, its
//! description and its own icon, with no arguments. Written through the
//! shell's link object, so it is a link Windows made, and replaced whole
//! when written again. Called on a thread inside a COM apartment.

// -- Std Imports --
use std::path::Path;

// -- Windows Imports --
use windows::Win32::System::Com::{CLSCTX_INPROC_SERVER, CoCreateInstance, IPersistFile};
use windows::Win32::UI::Shell::{IShellLinkW, ShellLink};
use windows::core::{HSTRING, Interface};

/// Write the link at `link` to `program`, which starts in `folder`.
pub fn write_shortcut(link: &Path, program: &Path, folder: &Path, description: &str) -> Result<(), String> {
    let program = HSTRING::from(program.as_os_str());
    let folder = HSTRING::from(folder.as_os_str());
    let description = HSTRING::from(description);
    let link_path = HSTRING::from(link.as_os_str());
    // SAFETY: COM calls in this thread's apartment; every string outlives
    // the call it is handed to, and the objects release when they drop.
    let written: windows::core::Result<()> = unsafe {
        (|| {
            let shell_link: IShellLinkW = CoCreateInstance(&ShellLink, None, CLSCTX_INPROC_SERVER)?;
            shell_link.SetPath(&program)?;
            shell_link.SetWorkingDirectory(&folder)?;
            shell_link.SetDescription(&description)?;
            shell_link.SetIconLocation(&program, 0)?;
            shell_link.cast::<IPersistFile>()?.Save(&link_path, true)
        })()
    };
    written.map_err(|error| format!("{}: {error}", link.display()))
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::write_shortcut;
    use crate::platform::ComApartment;

    #[test]
    fn a_link_written_in_a_scratch_folder_is_a_shell_link_file() {
        let _apartment = ComApartment::enter_single_threaded();
        let folder = std::env::temp_dir().join(format!("hexway-shortcut-{}", std::process::id()));
        std::fs::create_dir_all(&folder).expect("scratch");
        let link = folder.join("Hexway.lnk");
        let program = folder.join("hexway.exe");
        write_shortcut(&link, &program, &folder, "Hexway").expect("written");
        let bytes = std::fs::read(&link).expect("the link reads");
        assert_eq!(&bytes[..4], &[0x4C, 0, 0, 0], "a shell link's header size");
        write_shortcut(&link, &program, &folder, "Hexway").expect("written again over itself");
        let _ = std::fs::remove_dir_all(&folder);
    }
}
