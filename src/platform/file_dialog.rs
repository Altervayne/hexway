//! The system's Open dialog, for picking a picture. It is modal to its owner
//! and pumps messages until it closes, so it runs on the UI thread only from
//! `run_outside_handler`, never inside a handler: a modal loop there would
//! have the re-entrancy guard drop paints, ticks and wakeups.

// -- Std Imports --
use std::path::PathBuf;

// -- Windows Imports --
use windows::Win32::Foundation::ERROR_CANCELLED;
use windows::Win32::System::Com::{CLSCTX_INPROC_SERVER, CoCreateInstance, CoTaskMemFree};
use windows::Win32::UI::Shell::Common::COMDLG_FILTERSPEC;
use windows::Win32::UI::Shell::{
    FOS_FILEMUSTEXIST, FOS_FORCEFILESYSTEM, FOS_NOCHANGEDIR, FileOpenDialog, IFileOpenDialog,
    SIGDN_FILESYSPATH,
};
use windows::core::{HRESULT, w};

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

/// Ask for a picture file, the dialog owned by `owner`. `Ok(None)` when the
/// person cancels. Blocks until the dialog closes; call it only from
/// `run_outside_handler`.
pub fn pick_picture(owner: WindowHandle) -> Result<Option<PathBuf>, PickFailed> {
    let failed = |error: windows::core::Error| PickFailed::Dialog(error.code().0 as u32);
    let filters = [
        COMDLG_FILTERSPEC {
            pszName: w!("Pictures (PNG, JPG, BMP, ICO, GIF)"),
            pszSpec: w!("*.png;*.jpg;*.jpeg;*.bmp;*.ico;*.gif;*.tif;*.tiff;*.webp;*.heic"),
        },
        COMDLG_FILTERSPEC {
            pszName: w!("All files"),
            pszSpec: w!("*.*"),
        },
    ];
    // SAFETY: the dialog lives in this thread's apartment and is released on
    // return; the filter strings are static; the path the result hands over
    // is copied, then freed with the COM allocator that made it.
    unsafe {
        let dialog: IFileOpenDialog =
            CoCreateInstance(&FileOpenDialog, None, CLSCTX_INPROC_SERVER).map_err(failed)?;
        let options = dialog.GetOptions().map_err(failed)?;
        dialog
            .SetOptions(options | FOS_FILEMUSTEXIST | FOS_FORCEFILESYSTEM | FOS_NOCHANGEDIR)
            .map_err(failed)?;
        dialog.SetFileTypes(&filters).map_err(failed)?;
        dialog.SetTitle(w!("Choose a picture")).map_err(failed)?;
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
