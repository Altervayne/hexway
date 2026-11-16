//! Sending one folder, or one file, to the Recycle Bin, whole, through the
//! shell's file operation, with no window: on the item's own volume it is one
//! move, so it is all there or all gone, and the person can put it back. A
//! sink watches every delete before it happens and aborts the operation the
//! moment one would not go to the bin (a network folder, the bin turned off
//! or too small), so nothing is ever deleted permanently: the item stays,
//! and the result says so. A file is refused before the shell is asked when
//! it is not plainly a file of a fixed drive: a share and a removable drive
//! keep no bin, a folder is not a file, and a link would send the link and
//! not what it names. The tests that send a scratch folder and a scratch
//! file to the real bin are ignored; run them by hand with
//! `cargo test --lib the_bin_takes -- --ignored`.

// -- Std Imports --
use std::os::windows::fs::MetadataExt;
use std::path::Path;

// -- Crate Imports --
use crate::platform::{DriveKind, drive_kind};

// -- Windows Imports --
use windows::Win32::Foundation::E_ABORT;
use windows::Win32::Storage::FileSystem::FILE_ATTRIBUTE_REPARSE_POINT;
use windows::Win32::System::Com::{CLSCTX_INPROC_SERVER, CoCreateInstance};
use windows::Win32::UI::Shell::{
    FOF_ALLOWUNDO, FOF_NO_UI, FOFX_EARLYFAILURE, FOFX_RECYCLEONDELETE, FileOperation, IFileOperation,
    IFileOperationProgressSink, IFileOperationProgressSink_Impl, IShellItem, SHCreateItemFromParsingName,
    TSF_DELETE_RECYCLE_IF_POSSIBLE,
};
use windows::core::{HRESULT, PCWSTR, Ref, Result, implement};

/// What sending a folder or a file to the Recycle Bin did.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Recycling {
    /// There was nothing to send.
    Absent,
    Recycled,
    /// The folder or the file stays where it was.
    Refused,
}

/// Whether a delete the shell is about to make goes to the Recycle Bin, as
/// the flags it announces it with say.
fn goes_to_the_bin(flags: u32) -> bool {
    flags & TSF_DELETE_RECYCLE_IF_POSSIBLE.0 as u32 != 0
}

/// The sink that lets a delete through only when it goes to the bin.
#[implement(IFileOperationProgressSink)]
struct RecycleOnly;

impl IFileOperationProgressSink_Impl for RecycleOnly_Impl {
    fn PreDeleteItem(&self, flags: u32, _item: Ref<IShellItem>) -> Result<()> {
        if goes_to_the_bin(flags) { Ok(()) } else { Err(E_ABORT.into()) }
    }

    fn StartOperations(&self) -> Result<()> {
        Ok(())
    }

    fn FinishOperations(&self, _result: HRESULT) -> Result<()> {
        Ok(())
    }

    fn PreRenameItem(&self, _flags: u32, _item: Ref<IShellItem>, _name: &PCWSTR) -> Result<()> {
        Ok(())
    }

    fn PostRenameItem(
        &self,
        _flags: u32,
        _item: Ref<IShellItem>,
        _name: &PCWSTR,
        _result: HRESULT,
        _created: Ref<IShellItem>,
    ) -> Result<()> {
        Ok(())
    }

    fn PreMoveItem(&self, _flags: u32, _item: Ref<IShellItem>, _folder: Ref<IShellItem>, _name: &PCWSTR) -> Result<()> {
        Ok(())
    }

    fn PostMoveItem(
        &self,
        _flags: u32,
        _item: Ref<IShellItem>,
        _folder: Ref<IShellItem>,
        _name: &PCWSTR,
        _result: HRESULT,
        _created: Ref<IShellItem>,
    ) -> Result<()> {
        Ok(())
    }

    fn PreCopyItem(&self, _flags: u32, _item: Ref<IShellItem>, _folder: Ref<IShellItem>, _name: &PCWSTR) -> Result<()> {
        Ok(())
    }

    fn PostCopyItem(
        &self,
        _flags: u32,
        _item: Ref<IShellItem>,
        _folder: Ref<IShellItem>,
        _name: &PCWSTR,
        _result: HRESULT,
        _created: Ref<IShellItem>,
    ) -> Result<()> {
        Ok(())
    }

    fn PostDeleteItem(
        &self,
        _flags: u32,
        _item: Ref<IShellItem>,
        _result: HRESULT,
        _created: Ref<IShellItem>,
    ) -> Result<()> {
        Ok(())
    }

    fn PreNewItem(&self, _flags: u32, _folder: Ref<IShellItem>, _name: &PCWSTR) -> Result<()> {
        Ok(())
    }

    fn PostNewItem(
        &self,
        _flags: u32,
        _folder: Ref<IShellItem>,
        _name: &PCWSTR,
        _template: &PCWSTR,
        _attributes: u32,
        _result: HRESULT,
        _created: Ref<IShellItem>,
    ) -> Result<()> {
        Ok(())
    }

    fn UpdateProgress(&self, _total: u32, _done: u32) -> Result<()> {
        Ok(())
    }

    fn ResetTimer(&self) -> Result<()> {
        Ok(())
    }

    fn PauseTimer(&self) -> Result<()> {
        Ok(())
    }

    fn ResumeTimer(&self) -> Result<()> {
        Ok(())
    }
}

/// Send `folder` to the Recycle Bin, on a thread inside a COM apartment.
/// Only an absolute path below a root is ever handed to the shell.
pub fn recycle_folder(folder: &Path) -> Recycling {
    if !folder.is_absolute() || folder.parent().is_none() || folder.file_name().is_none() {
        return Recycling::Refused;
    }
    if !folder.exists() {
        return Recycling::Absent;
    }
    let performed = perform_recycle(folder);
    if performed.is_ok() && !folder.exists() { Recycling::Recycled } else { Recycling::Refused }
}

/// Send the file at `file` to the Recycle Bin, on a thread inside a COM
/// apartment. Refused before anything is touched: a path that is not
/// absolute, a root, one on a share, on a removable drive or on a letter no
/// drive answers to. Refused after one look: a folder, a symbolic link, and
/// any other reparse point whose target Windows cannot name. Never deleted
/// for good: the sink aborts a delete that would not go to the bin.
pub fn recycle_file(file: &Path) -> Recycling {
    if !file.is_absolute() || file.parent().is_none() || file.file_name().is_none() {
        return Recycling::Refused;
    }
    let Some(text) = file.to_str() else {
        return Recycling::Refused;
    };
    if drive_kind(text) != DriveKind::Fixed {
        return Recycling::Refused;
    }
    let metadata = match std::fs::symlink_metadata(file) {
        Ok(metadata) => metadata,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Recycling::Absent,
        Err(_) => return Recycling::Refused,
    };
    let reparse = metadata.file_attributes() & FILE_ATTRIBUTE_REPARSE_POINT.0 != 0;
    if !metadata.is_file() || metadata.file_type().is_symlink() || (reparse && std::fs::canonicalize(file).is_err()) {
        return Recycling::Refused;
    }
    let performed = perform_recycle(file);
    if performed.is_ok() && std::fs::symlink_metadata(file).is_err() { Recycling::Recycled } else { Recycling::Refused }
}

/// Run the one delete through the shell, the sink watching it.
fn perform_recycle(item: &Path) -> Result<()> {
    let path: Vec<u16> = item.as_os_str().to_string_lossy().encode_utf16().chain([0]).collect();
    let sink: IFileOperationProgressSink = RecycleOnly.into();
    // SAFETY: COM calls on this thread's apartment; the path outlives the
    // item's creation, and every object is released when it drops.
    unsafe {
        let operation: IFileOperation = CoCreateInstance(&FileOperation, None, CLSCTX_INPROC_SERVER)?;
        operation.SetOperationFlags(FOF_NO_UI | FOF_ALLOWUNDO | FOFX_RECYCLEONDELETE | FOFX_EARLYFAILURE)?;
        let item: IShellItem = SHCreateItemFromParsingName(PCWSTR(path.as_ptr()), None)?;
        let cookie = operation.Advise(&sink)?;
        operation.DeleteItem(&item, None)?;
        let performed = operation.PerformOperations();
        let _ = operation.Unadvise(cookie);
        performed?;
        if operation.GetAnyOperationsAborted()?.as_bool() {
            return Err(E_ABORT.into());
        }
    }
    Ok(())
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::{RecycleOnly, Recycling, goes_to_the_bin, recycle_file, recycle_folder};
    use crate::platform::ComApartment;
    use std::path::Path;
    use windows::Win32::Foundation::E_ABORT;
    use windows::Win32::UI::Shell::{IFileOperationProgressSink, TSF_DELETE_RECYCLE_IF_POSSIBLE};

    #[test]
    fn a_relative_path_or_a_root_is_refused_and_a_missing_folder_is_absent() {
        assert_eq!(recycle_folder(Path::new("Hexway")), Recycling::Refused);
        assert_eq!(recycle_folder(Path::new(r"C:\")), Recycling::Refused);
        assert_eq!(recycle_folder(Path::new("")), Recycling::Refused);
        let missing = std::env::temp_dir().join(format!("hexway-recycle-missing-{}", std::process::id()));
        assert_eq!(recycle_folder(&missing), Recycling::Absent);
    }

    #[test]
    fn a_file_is_refused_unless_it_is_plainly_a_file_with_a_whole_path_on_a_fixed_drive() {
        assert_eq!(recycle_file(Path::new("Screenshot.png")), Recycling::Refused, "relative");
        assert_eq!(recycle_file(Path::new(r"Shots\Screenshot.png")), Recycling::Refused, "relative");
        assert_eq!(recycle_file(Path::new(r"C:\")), Recycling::Refused, "a root");
        assert_eq!(recycle_file(Path::new("")), Recycling::Refused);
        assert_eq!(recycle_file(Path::new(r"\\server\share\Screenshot.png")), Recycling::Refused, "a share, never touched");
        let folder = std::env::temp_dir().join(format!("hexway-recycle-file-folder-{}", std::process::id()));
        std::fs::create_dir_all(&folder).expect("scratch");
        assert_eq!(recycle_file(&folder), Recycling::Refused, "a folder is not a file");
        assert!(folder.exists(), "and it stays");
        let missing = folder.join("gone.png");
        assert_eq!(recycle_file(&missing), Recycling::Absent);
        let _ = std::fs::remove_dir_all(&folder);
    }

    #[test]
    #[ignore = "sends a scratch file to the real Recycle Bin; run by hand"]
    fn a_scratch_file_the_bin_takes_goes_to_it() {
        let _apartment = ComApartment::enter_single_threaded();
        let file = std::env::temp_dir().join(format!("hexway-recycle-file-{}.png", std::process::id()));
        std::fs::write(&file, b"\x89PNG scratch").expect("scratch file");
        let recycled = recycle_file(&file);
        let _ = std::fs::remove_file(&file);
        assert_eq!(recycled, Recycling::Recycled);
    }

    #[test]
    fn the_sink_lets_through_only_a_delete_that_goes_to_the_bin() {
        let recycle = TSF_DELETE_RECYCLE_IF_POSSIBLE.0 as u32;
        assert!(goes_to_the_bin(recycle) && goes_to_the_bin(recycle | 0x1));
        assert!(!goes_to_the_bin(0) && !goes_to_the_bin(0x1));
        let sink: IFileOperationProgressSink = RecycleOnly.into();
        // SAFETY: a call on a sink of our own, with no item.
        let (kept, refused) = unsafe { (sink.PreDeleteItem(recycle, None), sink.PreDeleteItem(0, None)) };
        assert!(kept.is_ok());
        assert_eq!(refused.map_err(|error| error.code()), Err(E_ABORT), "a permanent delete aborts the operation");
    }

    #[test]
    #[ignore = "sends a scratch folder to the real Recycle Bin; run by hand"]
    fn a_scratch_folder_the_bin_takes_goes_to_it_whole() {
        let _apartment = ComApartment::enter_single_threaded();
        let folder = std::env::temp_dir().join(format!("hexway-recycle-test-{}", std::process::id()));
        std::fs::create_dir_all(folder.join("backups")).expect("scratch");
        std::fs::write(folder.join("backups").join("settings.ini"), b"[look]\r\n").expect("scratch file");
        let recycled = recycle_folder(&folder);
        let _ = std::fs::remove_dir_all(&folder);
        assert_eq!(recycled, Recycling::Recycled);
    }
}
