//! The system's Save dialog, for a setup file, an image or a video. Like
//! the Open dialog it is modal to its owner and pumps messages, so it runs
//! only from `run_outside_handler`. It asks before replacing a file, and it
//! only chooses a path: nothing is written here.

// -- Std Imports --
use std::path::PathBuf;

// -- Windows Imports --
use windows::Win32::Foundation::ERROR_CANCELLED;
use windows::Win32::System::Com::{CLSCTX_INPROC_SERVER, CoCreateInstance, CoTaskMemFree};
use windows::Win32::UI::Shell::Common::COMDLG_FILTERSPEC;
use windows::Win32::UI::Shell::{
    FOS_FORCEFILESYSTEM, FOS_NOCHANGEDIR, FOS_OVERWRITEPROMPT, FileSaveDialog, IFileSaveDialog, IShellItem,
    SHCreateItemFromParsingName, SIGDN_FILESYSPATH,
};
use windows::core::{HRESULT, HSTRING, PCWSTR, w};

// -- Crate Imports --
use super::file_dialog::PickFailed;
use super::window::WindowHandle;

/// What kind of file the Save dialog saves, which sets its type filter and
/// the extension it adds to a bare name.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SaveKind {
    /// A setup file, `.ini`.
    Setup,
    /// A PNG image.
    Png,
    /// An MP4 video.
    Mp4,
}

/// The words the Save dialog shows, in the language Hexway shows, the file
/// name it offers, and the folder it opens in.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SaveWords {
    pub title: String,
    /// The file type's name in the type list.
    pub file_type: String,
    pub file_name: String,
    pub kind: SaveKind,
    /// The folder the dialog opens in; `None`, or a folder Windows cannot
    /// name, leaves it where Windows would open it.
    pub folder: Option<PathBuf>,
}

/// A null-terminated UTF-16 copy of `text`.
fn wide(text: &str) -> Vec<u16> {
    text.encode_utf16().chain(std::iter::once(0)).collect()
}

/// Ask where to save a file, the dialog owned by `owner`. `Ok(None)` when
/// the person cancels. Blocks until the dialog closes; call it only from
/// `run_outside_handler`.
pub fn pick_save_path(
    owner: WindowHandle,
    words: &SaveWords,
) -> Result<Option<PathBuf>, PickFailed> {
    let failed = |error: windows::core::Error| PickFailed::Dialog(error.code().0 as u32);
    let (title, file_type, file_name) = (
        wide(&words.title),
        wide(&words.file_type),
        wide(&words.file_name),
    );
    let (spec, extension) = match words.kind {
        SaveKind::Setup => (w!("*.ini"), w!("ini")),
        SaveKind::Png => (w!("*.png"), w!("png")),
        SaveKind::Mp4 => (w!("*.mp4"), w!("mp4")),
    };
    let filters = [COMDLG_FILTERSPEC {
        pszName: PCWSTR(file_type.as_ptr()),
        pszSpec: spec,
    }];
    // SAFETY: the dialog lives in this thread's apartment and is released on
    // return; every string outlives the calls that read it; the path the
    // result hands over is copied, then freed with the COM allocator that
    // made it.
    unsafe {
        let dialog: IFileSaveDialog =
            CoCreateInstance(&FileSaveDialog, None, CLSCTX_INPROC_SERVER).map_err(failed)?;
        let options = dialog.GetOptions().map_err(failed)?;
        dialog
            .SetOptions(options | FOS_OVERWRITEPROMPT | FOS_FORCEFILESYSTEM | FOS_NOCHANGEDIR)
            .map_err(failed)?;
        dialog.SetFileTypes(&filters).map_err(failed)?;
        dialog.SetDefaultExtension(extension).map_err(failed)?;
        dialog
            .SetFileName(PCWSTR(file_name.as_ptr()))
            .map_err(failed)?;
        dialog.SetTitle(PCWSTR(title.as_ptr())).map_err(failed)?;
        let start_item = words.folder.as_ref().and_then(|folder| {
            SHCreateItemFromParsingName::<_, _, IShellItem>(&HSTRING::from(folder.as_os_str()), None).ok()
        });
        if let Some(item) = start_item {
            let _ = dialog.SetFolder(&item);
        }
        if let Err(error) = dialog.Show(Some(owner.hwnd())) {
            if error.code() == HRESULT::from_win32(ERROR_CANCELLED.0) {
                return Ok(None);
            }
            return Err(failed(error));
        }
        let item = dialog.GetResult().map_err(failed)?;
        let name = item.GetDisplayName(SIGDN_FILESYSPATH).map_err(failed)?;
        let path = name.to_string();
        CoTaskMemFree(Some(name.0 as *const core::ffi::c_void));
        Ok(path.ok().map(PathBuf::from))
    }
}
