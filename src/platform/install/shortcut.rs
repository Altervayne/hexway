//! Hexway's shortcuts, in the Start menu's Programs folder and on the
//! desktop: a shell link naming the installed program, its folder, its
//! description and its own icon, with no arguments, or a module's entry's
//! argument and the program's icon that entry shows. Written through the
//! shell's link object, so it is a link Windows made, and replaced whole
//! when written again; read back for the program it names, as stored, so a
//! link is only ever changed or removed when it is Hexway's. Called on a
//! thread inside a COM apartment.

// -- Std Imports --
use std::path::{Path, PathBuf};

// -- Windows Imports --
use windows::Win32::Foundation::E_ACCESSDENIED;
use windows::Win32::System::Com::{CLSCTX_INPROC_SERVER, CoCreateInstance, IPersistFile, STGM_READ};
use windows::Win32::UI::Shell::{IShellLinkW, SLGP_RAWPATH, ShellLink};
use windows::core::{HSTRING, Interface};

/// The longest path a link's target is read into.
const TARGET_ROOM: usize = 32_768;

/// Why a link was not written.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ShortcutFailed {
    /// Windows denied the write, as Controlled folder access does on the
    /// desktop, rather than failing for another reason.
    pub refused: bool,
    pub reason: String,
}

/// Write the link at `link` to `program`, which starts in `folder`.
#[cfg(test)]
pub fn write_shortcut(link: &Path, program: &Path, folder: &Path, description: &str) -> Result<(), ShortcutFailed> {
    write_program_shortcut(link, program, folder, description, ("", 0))
}

/// Write the link at `link` to `program`, which starts in `folder`, passing
/// it `arguments` and showing its icon at position `icon`.
pub fn write_program_shortcut(
    link: &Path,
    program: &Path,
    folder: &Path,
    description: &str,
    (arguments, icon): (&str, i32),
) -> Result<(), ShortcutFailed> {
    let program = HSTRING::from(program.as_os_str());
    let folder = HSTRING::from(folder.as_os_str());
    let description = HSTRING::from(description);
    let arguments = HSTRING::from(arguments);
    let link_path = HSTRING::from(link.as_os_str());
    // SAFETY: COM calls in this thread's apartment; every string outlives
    // the call it is handed to, and the objects release when they drop.
    let written: windows::core::Result<()> = unsafe {
        (|| {
            let shell_link: IShellLinkW = CoCreateInstance(&ShellLink, None, CLSCTX_INPROC_SERVER)?;
            shell_link.SetPath(&program)?;
            shell_link.SetArguments(&arguments)?;
            shell_link.SetWorkingDirectory(&folder)?;
            shell_link.SetDescription(&description)?;
            shell_link.SetIconLocation(&program, icon)?;
            shell_link.cast::<IPersistFile>()?.Save(&link_path, true)
        })()
    };
    written.map_err(|error| ShortcutFailed {
        refused: error.code() == E_ACCESSDENIED,
        reason: format!("{}: {error}", link.display()),
    })
}

/// The program the link at `link` names, as it was written; `None` when
/// there is no link there or it does not read as one.
pub fn shortcut_target(link: &Path) -> Option<PathBuf> {
    if !link.is_file() {
        return None;
    }
    let link_path = HSTRING::from(link.as_os_str());
    let mut target = vec![0u16; TARGET_ROOM];
    // SAFETY: COM calls in this thread's apartment; the path outlives the
    // load, and the target is written into `target`, at most its length.
    let read: windows::core::Result<()> = unsafe {
        (|| {
            let shell_link: IShellLinkW = CoCreateInstance(&ShellLink, None, CLSCTX_INPROC_SERVER)?;
            shell_link.cast::<IPersistFile>()?.Load(&link_path, STGM_READ)?;
            shell_link.GetPath(&mut target, std::ptr::null_mut(), SLGP_RAWPATH.0 as u32)
        })()
    };
    read.ok()?;
    let length = target.iter().position(|unit| *unit == 0).unwrap_or(target.len());
    Some(PathBuf::from(String::from_utf16_lossy(&target[..length]))).filter(|path| !path.as_os_str().is_empty())
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::{shortcut_target, write_program_shortcut, write_shortcut};
    use crate::platform::ComApartment;
    use windows::Win32::System::Com::{CLSCTX_INPROC_SERVER, CoCreateInstance, IPersistFile, STGM_READ};
    use windows::Win32::UI::Shell::{IShellLinkW, ShellLink};
    use windows::core::{HSTRING, Interface};

    #[test]
    fn a_link_written_in_a_scratch_folder_reads_back_its_program() {
        let _apartment = ComApartment::enter_single_threaded();
        let folder = std::env::temp_dir().join(format!("hexway-shortcut-{}", std::process::id()));
        std::fs::create_dir_all(&folder).expect("scratch");
        let link = folder.join("Hexway.lnk");
        let program = folder.join("hexway.exe");
        assert_eq!(shortcut_target(&link), None, "no link yet");
        write_shortcut(&link, &program, &folder, "Hexway").expect("written");
        let bytes = std::fs::read(&link).expect("the link reads");
        assert_eq!(&bytes[..4], &[0x4C, 0, 0, 0], "a shell link's header size");
        assert_eq!(shortcut_target(&link), Some(program.clone()));
        write_shortcut(&link, &program, &folder, "Hexway").expect("written again over itself");
        std::fs::write(folder.join("Mine.lnk"), b"not a link").expect("scratch");
        assert_eq!(shortcut_target(&folder.join("Mine.lnk")), None, "a file that is no link");
        let _ = std::fs::remove_dir_all(&folder);
    }

    /// The arguments and icon position the link at `link` holds.
    fn arguments_and_icon(link: &std::path::Path) -> (String, i32) {
        let link_path = HSTRING::from(link.as_os_str());
        let (mut arguments, mut icon_path, mut icon) = (vec![0u16; 1024], vec![0u16; 1024], 0);
        // SAFETY: COM calls in this thread's apartment; each text is written
        // into its buffer, at most its length.
        unsafe {
            let shell_link: IShellLinkW = CoCreateInstance(&ShellLink, None, CLSCTX_INPROC_SERVER).expect("a link");
            shell_link.cast::<IPersistFile>().expect("a file").Load(&link_path, STGM_READ).expect("loaded");
            shell_link.GetArguments(&mut arguments).expect("arguments");
            shell_link.GetIconLocation(&mut icon_path, &mut icon).expect("icon");
        }
        let end = arguments.iter().position(|unit| *unit == 0).unwrap_or(arguments.len());
        (String::from_utf16_lossy(&arguments[..end]), icon)
    }

    #[test]
    fn a_module_entry_passes_its_argument_and_shows_its_own_icon() {
        let _apartment = ComApartment::enter_single_threaded();
        let folder = std::env::temp_dir().join(format!("hexway-shortcut-module-{}", std::process::id()));
        std::fs::create_dir_all(&folder).expect("scratch");
        let (link, program) = (folder.join("Hexspan.lnk"), folder.join("hexpick.exe"));
        write_program_shortcut(&link, &program, &folder, "Hexspan", ("--measure", 1)).expect("written");
        assert_eq!(shortcut_target(&link), Some(program.clone()), "the same program as Hexpick's entry");
        assert_eq!(arguments_and_icon(&link), ("--measure".to_owned(), 1));
        write_shortcut(&folder.join("Hexpick.lnk"), &program, &folder, "Hexpick").expect("written");
        assert_eq!(arguments_and_icon(&folder.join("Hexpick.lnk")), (String::new(), 0));
        let _ = std::fs::remove_dir_all(&folder);
    }
}
