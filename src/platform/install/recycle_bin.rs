//! Sending one folder to the Recycle Bin, whole, through the shell's file
//! operation, with no window: on the folder's own volume it is one move, so
//! the folder is all there or all gone, and the person can put it back. A
//! sink watches every delete before it happens and aborts the operation the
//! moment one would not go to the bin (a network folder, the bin turned off
//! or too small), so nothing is ever deleted permanently: the folder stays,
//! and the result says so. The test that sends a scratch folder to the real
//! bin is ignored; run it by hand with
//! `cargo test --lib a_scratch_folder_the_bin_takes -- --ignored`.

// -- Std Imports --
use std::path::Path;

// -- Windows Imports --
use windows::Win32::Foundation::E_ABORT;
use windows::Win32::System::Com::{CLSCTX_INPROC_SERVER, CoCreateInstance};
use windows::Win32::UI::Shell::{
    FOF_ALLOWUNDO, FOF_NO_UI, FOFX_EARLYFAILURE, FOFX_RECYCLEONDELETE, FileOperation, IFileOperation,
    IFileOperationProgressSink, IFileOperationProgressSink_Impl, IShellItem, SHCreateItemFromParsingName,
    TSF_DELETE_RECYCLE_IF_POSSIBLE,
};
use windows::core::{HRESULT, PCWSTR, Ref, Result, implement};

/// What sending a folder to the Recycle Bin did.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Recycling {
    /// There was no folder to send.
    Absent,
    Recycled,
    /// The folder stays where it was.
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

/// Run the one delete through the shell, the sink watching it.
fn perform_recycle(folder: &Path) -> Result<()> {
    let path: Vec<u16> = folder.as_os_str().to_string_lossy().encode_utf16().chain([0]).collect();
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
    use super::{RecycleOnly, Recycling, goes_to_the_bin, recycle_folder};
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
