//! What Windows says a file is, read through one handle opened for its
//! attributes only, with every kind of sharing, so a file another program
//! writes or deletes is never held up: its size, its last-write FILETIME,
//! the serial of its volume and, where the file system keeps one that
//! survives a rename (NTFS, ReFS), its 128-bit file id. A file id opens the
//! file again wherever it was moved on that volume. The volume's 32-bit
//! serial comes from the volume information call, which every local file
//! system answers for a file or a folder alike (FAT and exFAT included), so
//! the serial a file was read with and the serial of a folder now in its
//! place compare like for like. A look tells a file
//! that is not there from a drive that is not ready (no media, not
//! connected, locked) and from a refusal that says nothing about the file
//! (access denied, a sharing violation). Both calls block on a sleeping or
//! unplugged drive: run them off the UI thread, and never for a path on a
//! network share.

// -- Std Imports --
use std::ffi::OsString;
use std::os::windows::ffi::OsStringExt;
use std::path::{Path, PathBuf};

// -- Windows Imports --
use windows::Win32::Foundation::{
    CloseHandle, ERROR_DEV_NOT_EXIST, ERROR_DEVICE_NOT_CONNECTED, ERROR_FILE_NOT_FOUND, ERROR_INSUFFICIENT_BUFFER,
    ERROR_INVALID_DRIVE, ERROR_INVALID_PARAMETER, ERROR_NO_MEDIA_IN_DRIVE, ERROR_NOT_READY, ERROR_PATH_NOT_FOUND, ERROR_UNRECOGNIZED_VOLUME,
    FVE_E_LOCKED_VOLUME, HANDLE, WIN32_ERROR,
};
use windows::Win32::Storage::FileSystem::{
    CreateFileW, ExtendedFileIdType, FILE_BASIC_INFO, FILE_FLAG_BACKUP_SEMANTICS, FILE_ID_128, FILE_ID_DESCRIPTOR,
    FILE_ID_DESCRIPTOR_0, FILE_ID_INFO, FILE_INFO_BY_HANDLE_CLASS, FILE_NAME_NORMALIZED, FILE_READ_ATTRIBUTES,
    FILE_SHARE_DELETE, FILE_SHARE_READ, FILE_SHARE_WRITE, FILE_STANDARD_INFO, FileBasicInfo, FileIdInfo,
    FileStandardInfo, GETFINALPATHNAMEBYHANDLE_FLAGS, GetFileInformationByHandleEx, GetFinalPathNameByHandleW,
    GetVolumeInformationByHandleW, OPEN_EXISTING, OpenFileById, VOLUME_NAME_DOS,
};
use windows::Win32::System::SystemServices::FILE_SUPPORTS_OPEN_BY_FILE_ID;
use windows::core::{HRESULT, PCWSTR};

// -- Crate Imports --
use super::file_move::wide;

/// The units a final path is first read into; a longer one is read again
/// at its size.
const FIRST_PATH_UNITS: usize = 512;
/// The most reads of a final path: one that keeps growing between reads
/// (a folder renamed again and again) is given up on.
const FINAL_PATH_PASSES: usize = 3;
/// The errors that mean nothing is at a path.
const ABSENT: [WIN32_ERROR; 2] = [ERROR_FILE_NOT_FOUND, ERROR_PATH_NOT_FOUND];
/// The errors that mean no file has an id: `OpenFileById` answers an
/// unknown id as an invalid parameter.
const ABSENT_BY_ID: [WIN32_ERROR; 3] = [ERROR_FILE_NOT_FOUND, ERROR_PATH_NOT_FOUND, ERROR_INVALID_PARAMETER];
/// The errors that mean the drive cannot be read now; a locked BitLocker
/// volume answers `FVE_E_LOCKED_VOLUME`.
const NOT_READY: [WIN32_ERROR; 6] = [
    ERROR_NOT_READY,
    ERROR_NO_MEDIA_IN_DRIVE,
    ERROR_DEVICE_NOT_CONNECTED,
    ERROR_DEV_NOT_EXIST,
    ERROR_UNRECOGNIZED_VOLUME,
    ERROR_INVALID_DRIVE,
];

/// A file as Windows describes it now.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct FileIdentity {
    pub size: u64,
    /// The last-write time as a FILETIME, 100 ns since 1601.
    pub written: u64,
    /// The serial of the volume it is on, as its file id names it; the
    /// 32-bit serial where the file system gives no file id at all.
    pub volume: u64,
    /// Its id on that volume; `None` where the file system keeps no id that
    /// survives a rename (FAT, exFAT).
    pub id: Option<[u8; 16]>,
    /// The volume's 32-bit serial, as `volume_serial` reads it for any
    /// folder of the same volume; `None` when Windows did not say.
    pub serial: Option<u32>,
}

/// What a look found.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum FileLook<Found> {
    Found(Found),
    /// Nothing is there, or only a folder or a file being deleted.
    Absent,
    /// The drive has no media, is not connected, or is locked.
    NotReady,
    /// Windows refused for a reason that says nothing of the file (access
    /// denied, a sharing violation): its HRESULT.
    Refused(i32),
}

/// A handle opened for attributes only, closed on drop.
struct AttributeHandle(HANDLE);

impl AttributeHandle {
    /// Open the file or folder at `path`.
    fn open(path: &Path) -> Result<AttributeHandle, HRESULT> {
        let path = wide(path);
        // SAFETY: `path` is a NUL-terminated wide string that outlives the
        // call; attribute access with every sharing mode takes no lock on
        // the file, and the handle is owned by the returned value.
        let handle = unsafe {
            CreateFileW(
                PCWSTR(path.as_ptr()),
                FILE_READ_ATTRIBUTES.0,
                FILE_SHARE_READ | FILE_SHARE_WRITE | FILE_SHARE_DELETE,
                None,
                OPEN_EXISTING,
                FILE_FLAG_BACKUP_SEMANTICS,
                None,
            )
        };
        handle.map(AttributeHandle).map_err(|error| error.code())
    }

    /// The information of class `class`, read into a `Value`.
    fn information<Value: Default>(&self, class: FILE_INFO_BY_HANDLE_CLASS) -> Result<Value, HRESULT> {
        let mut value = Value::default();
        let size = u32::try_from(std::mem::size_of::<Value>()).unwrap_or(u32::MAX);
        // SAFETY: the buffer is a `Value`, the structure `class` fills, and
        // its size is passed with it; the handle is open.
        unsafe { GetFileInformationByHandleEx(self.0, class, std::ptr::from_mut(&mut value).cast(), size) }
            .map_err(|error| error.code())?;
        Ok(value)
    }

    /// The handle's standard information when it is a file that is not
    /// being deleted. A deleted file another program still holds open stays
    /// reachable by its id, under the volume's `$Extend\$Deleted`, until
    /// that program lets go.
    fn standing_file(&self) -> Result<Option<FILE_STANDARD_INFO>, HRESULT> {
        let standard: FILE_STANDARD_INFO = self.information(FileStandardInfo)?;
        Ok((!standard.Directory && !standard.DeletePending).then_some(standard))
    }

    /// Whether the file system the handle is on can open a file by its id.
    fn opens_by_id(&self) -> bool {
        let mut flags = 0u32;
        // SAFETY: only the flags are asked for, into a local; the handle is open.
        let read = unsafe { GetVolumeInformationByHandleW(self.0, None, None, None, Some(&mut flags), None) };
        read.is_ok() && flags & FILE_SUPPORTS_OPEN_BY_FILE_ID != 0
    }

    /// The 32-bit serial of the volume the handle is on.
    fn volume_serial(&self) -> Result<u32, HRESULT> {
        let mut serial = 0u32;
        // SAFETY: only the serial is asked for, into a local; the handle is open.
        unsafe { GetVolumeInformationByHandleW(self.0, None, Some(&mut serial), None, None, None) }
            .map_err(|error| error.code())?;
        Ok(serial)
    }
}

impl Drop for AttributeHandle {
    fn drop(&mut self) {
        // SAFETY: the handle `open` made, closed once.
        unsafe {
            let _ = CloseHandle(self.0);
        }
    }
}

/// The full path Windows has for `handle`, drive-letter form, no link on the way.
/// # Safety
/// `handle` must be an open file or folder.
pub(super) unsafe fn final_path_of(handle: HANDLE) -> Result<PathBuf, HRESULT> {
    let mut units = vec![0u16; FIRST_PATH_UNITS];
    // The normalized name with its drive letter.
    let flags = GETFINALPATHNAMEBYHANDLE_FLAGS(FILE_NAME_NORMALIZED.0 | VOLUME_NAME_DOS.0);
    for _ in 0..FINAL_PATH_PASSES {
        // SAFETY: the buffer and its length are passed together; the caller's handle is open.
        let length = unsafe { GetFinalPathNameByHandleW(handle, &mut units, flags) } as usize;
        if length == 0 {
            return Err(windows::core::Error::from_thread().code());
        }
        if length < units.len() {
            return Ok(without_verbatim_prefix(&units[..length]));
        }
        units = vec![0u16; length];
    }
    Err(HRESULT::from_win32(ERROR_INSUFFICIENT_BUFFER.0))
}

/// Where `path` really is, links followed. Never call it for a network path.
pub fn final_path_at(path: &Path) -> Option<PathBuf> {
    // SAFETY: the handle is open.
    AttributeHandle::open(path).and_then(|handle| unsafe { final_path_of(handle.0) }).ok()
}

/// The file at `path` as it is now. Never call it for a network path.
pub fn file_identity(path: &Path) -> FileLook<FileIdentity> {
    let identity = AttributeHandle::open(path).and_then(|handle| identity_of(&handle));
    looked(identity, &ABSENT)
}

/// The 32-bit serial of the volume the folder (or file) at `path` is on,
/// the same `FileIdentity::serial` reads. Never call it for a network path.
pub fn volume_serial(path: &Path) -> FileLook<u32> {
    let serial = AttributeHandle::open(path).and_then(|handle| handle.volume_serial());
    looked(serial.map(Some), &ABSENT)
}

/// The path of the file whose id is `id` on the volume `hint` is on (any
/// folder of it, such as `C:\`), wherever the file now is; absent when no
/// file has it or the volume does not open files by id. Never call it for
/// a network volume.
pub fn find_by_file_id(hint: &Path, id: [u8; 16]) -> FileLook<PathBuf> {
    let volume = match AttributeHandle::open(hint) {
        Ok(volume) => volume,
        Err(code) => return look_of_error(code, &ABSENT),
    };
    if !volume.opens_by_id() {
        return FileLook::Absent;
    }
    let descriptor = FILE_ID_DESCRIPTOR {
        dwSize: u32::try_from(std::mem::size_of::<FILE_ID_DESCRIPTOR>()).unwrap_or(u32::MAX),
        Type: ExtendedFileIdType,
        Anonymous: FILE_ID_DESCRIPTOR_0 { ExtendedFileId: FILE_ID_128 { Identifier: id } },
    };
    // SAFETY: the volume handle is open and the descriptor outlives the
    // call; attribute access with every sharing mode, and the handle is
    // owned by the value made from it.
    let found = unsafe {
        OpenFileById(
            volume.0,
            &raw const descriptor,
            FILE_READ_ATTRIBUTES.0,
            FILE_SHARE_READ | FILE_SHARE_WRITE | FILE_SHARE_DELETE,
            None,
            FILE_FLAG_BACKUP_SEMANTICS,
        )
    };
    let found = match found {
        Ok(found) => AttributeHandle(found),
        Err(error) => return look_of_error(error.code(), &ABSENT_BY_ID),
    };
    // SAFETY: the handle is open.
    let path = found.standing_file().and_then(|standing| standing.map(|_| unsafe { final_path_of(found.0) }).transpose());
    looked(path, &ABSENT)
}

fn identity_of(handle: &AttributeHandle) -> Result<Option<FileIdentity>, HRESULT> {
    let Some(standard) = handle.standing_file()? else {
        return Ok(None);
    };
    let basic: FILE_BASIC_INFO = handle.information(FileBasicInfo)?;
    // A file system with no file ids at all may refuse the class: the file
    // is still described, with its serial from the volume information call.
    let file_id: Option<FILE_ID_INFO> = handle.information(FileIdInfo).ok();
    let serial = handle.volume_serial().ok();
    let id = file_id.map(|file_id| file_id.FileId.Identifier).filter(|id| *id != [0; 16] && handle.opens_by_id());
    Ok(Some(FileIdentity {
        size: u64::try_from(standard.EndOfFile).unwrap_or(0),
        written: u64::try_from(basic.LastWriteTime).unwrap_or(0),
        volume: file_id.map_or(u64::from(serial.unwrap_or(0)), |file_id| file_id.VolumeSerialNumber),
        id,
        serial,
    }))
}

/// `result` as a look: nothing found is absent, an error is judged with
/// `absent` as the errors that mean nothing is there.
fn looked<Found>(result: Result<Option<Found>, HRESULT>, absent: &[WIN32_ERROR]) -> FileLook<Found> {
    match result {
        Ok(Some(found)) => FileLook::Found(found),
        Ok(None) => FileLook::Absent,
        Err(code) => look_of_error(code, absent),
    }
}

/// What the error `code` says of a look, `absent` being the errors that
/// mean nothing is there.
fn look_of_error<Found>(code: HRESULT, absent: &[WIN32_ERROR]) -> FileLook<Found> {
    let is_one_of = |errors: &[WIN32_ERROR]| errors.iter().any(|error| HRESULT::from_win32(error.0) == code);
    if is_one_of(absent) {
        FileLook::Absent
    } else if is_one_of(&NOT_READY) || code == FVE_E_LOCKED_VOLUME {
        FileLook::NotReady
    } else {
        FileLook::Refused(code.0)
    }
}

/// `units` as a path, the `\\?\` prefix taken off a drive-letter path.
fn without_verbatim_prefix(units: &[u16]) -> PathBuf {
    let path = OsString::from_wide(units);
    let text = path.to_string_lossy();
    let drive = text.strip_prefix(r"\\?\").filter(|rest| rest.as_bytes().get(1) == Some(&b':'));
    match drive {
        Some(rest) if path.to_str().is_some() => PathBuf::from(rest),
        _ => PathBuf::from(path),
    }
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::{
        ABSENT, ABSENT_BY_ID, FileLook, file_identity, find_by_file_id, look_of_error, volume_serial, without_verbatim_prefix,
    };
    use crate::config::scratch::ScratchDirectory;
    use std::os::windows::fs::MetadataExt;
    use std::path::{Path, PathBuf};
    use windows::Win32::Foundation::{
        ERROR_ACCESS_DENIED, ERROR_FILE_NOT_FOUND, ERROR_INVALID_PARAMETER, ERROR_NO_MEDIA_IN_DRIVE, ERROR_NOT_READY,
        ERROR_SHARING_VIOLATION, FVE_E_LOCKED_VOLUME,
    };
    use windows::core::HRESULT;

    fn volume_root(path: &Path) -> PathBuf {
        path.ancestors().last().expect("a root").to_owned()
    }

    fn found<Found>(look: FileLook<Found>) -> Found {
        match look {
            FileLook::Found(found) => found,
            _ => panic!("not found"),
        }
    }

    #[test]
    fn a_file_reads_as_its_size_and_write_time_and_a_folder_or_nothing_as_absent() {
        let scratch = ScratchDirectory::new("file_identity_read");
        let path = scratch.write("capture.png", b"\x89PNG pixels");
        let identity = found(file_identity(&path));
        let metadata = std::fs::metadata(&path).expect("there");
        assert_eq!((identity.size, identity.written), (metadata.len(), metadata.last_write_time()));
        assert_eq!(file_identity(&scratch.path), FileLook::Absent, "a folder is no file");
        assert_eq!(file_identity(&scratch.path.join("gone.png")), FileLook::Absent);
        assert_eq!(file_identity(&scratch.path.join("no folder").join("gone.png")), FileLook::Absent);
    }

    #[test]
    fn a_file_s_serial_is_the_serial_of_its_folder_and_of_its_volume_root() {
        let scratch = ScratchDirectory::new("file_identity_serial");
        let path = scratch.write("capture.png", b"\x89PNG pixels");
        let serial = found(file_identity(&path)).serial.expect("every local volume has a serial");
        assert_eq!(found(volume_serial(&scratch.path)), serial);
        assert_eq!(found(volume_serial(&volume_root(&path))), serial);
        assert_eq!(volume_serial(&scratch.path.join("no folder")), FileLook::Absent);
    }

    #[test]
    fn only_a_missing_name_is_absent_a_drive_without_media_is_not_ready_and_a_refusal_is_neither() {
        let code = |error: windows::Win32::Foundation::WIN32_ERROR| HRESULT::from_win32(error.0);
        assert_eq!(look_of_error::<()>(code(ERROR_FILE_NOT_FOUND), &ABSENT), FileLook::Absent);
        assert_eq!(look_of_error::<()>(code(ERROR_NOT_READY), &ABSENT), FileLook::NotReady);
        assert_eq!(look_of_error::<()>(code(ERROR_NO_MEDIA_IN_DRIVE), &ABSENT), FileLook::NotReady);
        assert_eq!(look_of_error::<()>(FVE_E_LOCKED_VOLUME, &ABSENT), FileLook::NotReady, "a locked volume");
        for refusal in [ERROR_ACCESS_DENIED, ERROR_SHARING_VIOLATION, ERROR_INVALID_PARAMETER] {
            assert_eq!(look_of_error::<()>(code(refusal), &ABSENT), FileLook::Refused(code(refusal).0));
        }
        assert_eq!(look_of_error::<()>(code(ERROR_INVALID_PARAMETER), &ABSENT_BY_ID), FileLook::Absent, "an id no file has");
    }

    #[test]
    fn a_file_renamed_on_its_volume_is_found_by_its_id_and_a_deleted_one_is_not() {
        let scratch = ScratchDirectory::new("file_identity_follow");
        let path = scratch.write("capture.png", b"\x89PNG pixels");
        let identity = found(file_identity(&path));
        let Some(id) = identity.id else {
            eprintln!("the scratch volume keeps no file ids; nothing to follow");
            return;
        };
        let root = volume_root(&path);
        std::fs::create_dir_all(scratch.path.join("moved")).expect("made");
        let moved = scratch.path.join("moved").join("renamed.png");
        std::fs::rename(&path, &moved).expect("renamed");
        let followed = found(find_by_file_id(&root, id));
        let canonical = |path: &Path| std::fs::canonicalize(path).expect("there");
        assert_eq!(canonical(&followed), canonical(&moved));
        assert!(!followed.to_string_lossy().starts_with(r"\\?\"), "drive-letter form: {}", followed.display());
        assert_eq!(canonical(&found(find_by_file_id(&scratch.path, id))), canonical(&moved), "any folder of the volume");
        let again = found(file_identity(&followed));
        assert_eq!((again.volume, again.id, again.size), (identity.volume, identity.id, identity.size));
        // A handle held elsewhere, as a scanner holds one, keeps the deleted file pending.
        let held = std::fs::File::open(&moved).expect("opened");
        std::fs::remove_file(&moved).expect("deleted");
        assert_eq!(find_by_file_id(&root, id), FileLook::Absent, "a file being deleted is not found");
        assert_eq!(file_identity(&moved), FileLook::Absent);
        drop(held);
        assert_eq!(find_by_file_id(&root, id), FileLook::Absent, "a deleted file is not found");
        assert_eq!(find_by_file_id(&scratch.path.join("no such folder"), id), FileLook::Absent);
    }

    #[test]
    fn the_verbatim_prefix_is_taken_off_a_drive_path_only() {
        let units = |text: &str| text.encode_utf16().collect::<Vec<u16>>();
        assert_eq!(without_verbatim_prefix(&units(r"\\?\C:\Pictures\a.png")), Path::new(r"C:\Pictures\a.png"));
        assert_eq!(
            without_verbatim_prefix(&units(r"\\?\UNC\host\share\a.png")),
            Path::new(r"\\?\UNC\host\share\a.png"),
            "a share keeps its form"
        );
    }
}
