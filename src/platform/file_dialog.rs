//! The system's Open dialog, for picking a picture, a calendar file, any file,
//! or a folder, opening where Windows chooses or in a folder the caller
//! names. It is modal to its owner and pumps messages until it closes,
//! so it runs on the UI thread only from `run_outside_handler`, never inside a
//! handler: a modal loop there would have the re-entrancy guard drop paints,
//! ticks and wakeups.

// -- Std Imports --
use std::path::{Path, PathBuf};

// -- Windows Imports --
use windows::Win32::Foundation::ERROR_CANCELLED;
use windows::Win32::System::Com::{CLSCTX_INPROC_SERVER, CoCreateInstance, CoTaskMemFree};
use windows::Win32::UI::Shell::Common::COMDLG_FILTERSPEC;
use windows::Win32::UI::Shell::{
    FOS_ALLOWMULTISELECT, FOS_FILEMUSTEXIST, FOS_FORCEFILESYSTEM, FOS_NOCHANGEDIR, FOS_NODEREFERENCELINKS,
    FOS_PICKFOLDERS, FileOpenDialog, IFileOpenDialog, IShellItem, SHCreateItemFromParsingName, SIGDN_FILESYSPATH,
};
use windows::core::{HRESULT, HSTRING, PCWSTR, w};

// -- Crate Imports --
use super::window::WindowHandle;

/// Why a pick did not give a path.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PickFailed {
    /// The dialog could not be made or shown, with its error code.
    Dialog(u32),
}

impl std::fmt::Display for PickFailed {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            PickFailed::Dialog(code) => {
                write!(formatter, "the Open dialog failed (hresult 0x{code:08X})")
            }
        }
    }
}

/// The words the Open dialog shows, in the language Hexway shows.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PickerWords {
    pub title: String,
    /// The pictures filter's name.
    pub pictures: String,
    /// The every-file filter's name.
    pub all_files: String,
    /// The calendar files' filter's name.
    pub calendars: String,
}

/// What the Open dialog picks.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PickKind {
    /// A picture, with the every-file filter after the pictures one.
    Picture,
    /// Any file; a shortcut is picked as itself, not as what it points at.
    File,
    /// A calendar file, with the every-file filter after the calendars one.
    Calendar,
    Folder,
}

/// A null-terminated UTF-16 copy of `text`, for a `PCWSTR` argument.
fn wide(text: &str) -> Vec<u16> {
    text.encode_utf16().chain(std::iter::once(0)).collect()
}

/// Ask for a picture file, the dialog owned by `owner` and worded by `words`.
/// `Ok(None)` when the person cancels. Blocks until the dialog closes; call it
/// only from `run_outside_handler`.
pub fn pick_picture(
    owner: WindowHandle,
    words: &PickerWords,
) -> Result<Option<PathBuf>, PickFailed> {
    pick_path(owner, words, PickKind::Picture)
}

/// Ask for a path of `kind`, as `pick_picture` does.
pub fn pick_path(
    owner: WindowHandle,
    words: &PickerWords,
    kind: PickKind,
) -> Result<Option<PathBuf>, PickFailed> {
    pick_path_in(owner, words, kind, None)
}

/// Ask for a path of `kind`, the dialog opening in `start` when it names a
/// folder that is there, as `pick_picture` does.
pub fn pick_path_in(
    owner: WindowHandle,
    words: &PickerWords,
    kind: PickKind,
    start: Option<&Path>,
) -> Result<Option<PathBuf>, PickFailed> {
    let Some(dialog) = shown_dialog(owner, words, (kind, false), start)? else {
        return Ok(None);
    };
    // SAFETY: the dialog closed on a pick, on the thread that made it.
    let item = unsafe { dialog.GetResult() }.map_err(failed)?;
    file_path(&item)
}

/// Ask for any number of files, as `pick_picture` asks for one: a shortcut is
/// picked as itself. `Ok(None)` when the person cancels.
pub fn pick_files(owner: WindowHandle, words: &PickerWords) -> Result<Option<Vec<PathBuf>>, PickFailed> {
    let Some(dialog) = shown_dialog(owner, words, (PickKind::File, true), None)? else {
        return Ok(None);
    };
    // SAFETY: the dialog closed on a pick, on the thread that made it, and its
    // items are asked for by the count it gives.
    let items: Vec<IShellItem> = unsafe {
        let picked = dialog.GetResults().map_err(failed)?;
        let count = picked.GetCount().map_err(failed)?;
        (0..count).map(|index| picked.GetItemAt(index)).collect::<Result<_, _>>().map_err(failed)?
    };
    let paths: Vec<Option<PathBuf>> = items.iter().map(file_path).collect::<Result<_, _>>()?;
    Ok(Some(paths.into_iter().flatten().collect()))
}

fn failed(error: windows::core::Error) -> PickFailed {
    PickFailed::Dialog(error.code().0 as u32)
}

/// The path of `item`, when it is text.
fn file_path(item: &IShellItem) -> Result<Option<PathBuf>, PickFailed> {
    // SAFETY: the name is copied, then freed with the COM allocator that made
    // it.
    unsafe {
        let name = item.GetDisplayName(SIGDN_FILESYSPATH).map_err(failed)?;
        let path = name.to_string();
        CoTaskMemFree(Some(name.0 as *const core::ffi::c_void));
        Ok(path.ok().map(PathBuf::from))
    }
}

/// The dialog closed on a pick of `kind`, of one path or `several`; `None` when
/// the person cancelled.
fn shown_dialog(
    owner: WindowHandle,
    words: &PickerWords,
    (kind, several): (PickKind, bool),
    start: Option<&Path>,
) -> Result<Option<IFileOpenDialog>, PickFailed> {
    let (title, pictures, all_files, calendars) = (
        wide(&words.title),
        wide(&words.pictures),
        wide(&words.all_files),
        wide(&words.calendars),
    );
    let every_file = COMDLG_FILTERSPEC {
        pszName: PCWSTR(all_files.as_ptr()),
        pszSpec: w!("*.*"),
    };
    let picture_filters = [
        COMDLG_FILTERSPEC {
            pszName: PCWSTR(pictures.as_ptr()),
            pszSpec: w!("*.png;*.jpg;*.jpeg;*.bmp;*.ico;*.gif;*.tif;*.tiff;*.webp;*.heic"),
        },
        every_file,
    ];
    let calendar_filters = [
        COMDLG_FILTERSPEC {
            pszName: PCWSTR(calendars.as_ptr()),
            pszSpec: w!("*.ics"),
        },
        every_file,
    ];
    let (filters, extra): (&[COMDLG_FILTERSPEC], _) = match kind {
        PickKind::Calendar => (&calendar_filters, FOS_FILEMUSTEXIST),
        PickKind::Picture => (&picture_filters, FOS_FILEMUSTEXIST),
        PickKind::File => (&picture_filters[1..], FOS_FILEMUSTEXIST | FOS_NODEREFERENCELINKS),
        PickKind::Folder => (&[], FOS_PICKFOLDERS),
    };
    let extra = if several { extra | FOS_ALLOWMULTISELECT } else { extra };
    // SAFETY: the dialog lives in this thread's apartment and stays on it; the
    // filter and title strings outlive every call that reads them.
    unsafe {
        let dialog: IFileOpenDialog =
            CoCreateInstance(&FileOpenDialog, None, CLSCTX_INPROC_SERVER).map_err(failed)?;
        let options = dialog.GetOptions().map_err(failed)?;
        dialog
            .SetOptions(options | extra | FOS_FORCEFILESYSTEM | FOS_NOCHANGEDIR)
            .map_err(failed)?;
        if !filters.is_empty() {
            dialog.SetFileTypes(filters).map_err(failed)?;
        }
        dialog.SetTitle(PCWSTR(title.as_ptr())).map_err(failed)?;
        // A start folder that is gone, or that Windows cannot name as an
        // item, leaves the dialog where Windows would open it.
        let start_item = start
            .filter(|start| start.is_dir())
            .and_then(|start| SHCreateItemFromParsingName::<_, _, IShellItem>(&HSTRING::from(start.as_os_str()), None).ok());
        if let Some(item) = start_item {
            let _ = dialog.SetFolder(&item);
        }
        if let Err(error) = dialog.Show(Some(owner.hwnd())) {
            if error.code() == HRESULT::from_win32(ERROR_CANCELLED.0) {
                return Ok(None);
            }
            return Err(failed(error));
        }
        Ok(Some(dialog))
    }
}
