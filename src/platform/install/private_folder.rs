//! A folder only the person running Setup, the system and administrators can
//! reach. A folder made outside the person's profile otherwise inherits the
//! drive's list, which commonly lets any signed-in account change what is in
//! it, and so replace `hexway.exe` there. The access list is built by hand
//! and handed to the creation itself, so the folder is never open to others,
//! not even for a moment; it is protected from what its parent would pass
//! down, and what it lets in passes down to every file made inside it.

// -- Std Imports --
use std::path::Path;

// -- Windows Imports --
use windows::Win32::Foundation::{CloseHandle, HANDLE};
use windows::Win32::Security::{
    ACCESS_ALLOWED_ACE, ACL, ACL_REVISION, AddAccessAllowedAceEx, CONTAINER_INHERIT_ACE, CreateWellKnownSid,
    DACL_SECURITY_INFORMATION, EqualSid, GetAce, GetFileSecurityW, GetLengthSid, GetSecurityDescriptorControl,
    GetSecurityDescriptorDacl, GetSecurityDescriptorOwner, GetTokenInformation, InitializeAcl,
    InitializeSecurityDescriptor, OBJECT_INHERIT_ACE, OWNER_SECURITY_INFORMATION, PSECURITY_DESCRIPTOR, PSID,
    SECURITY_ATTRIBUTES, SECURITY_DESCRIPTOR, SECURITY_MAX_SID_SIZE, SE_DACL_PROTECTED, SetSecurityDescriptorControl,
    SetSecurityDescriptorDacl, TOKEN_QUERY, TOKEN_USER, TokenUser, WELL_KNOWN_SID_TYPE, WinBuiltinAdministratorsSid,
    WinLocalSystemSid,
};
use windows::core::BOOL;
use windows::Win32::Storage::FileSystem::{CreateDirectoryW, FILE_ALL_ACCESS};
use windows::Win32::System::SystemServices::SECURITY_DESCRIPTOR_REVISION;
use windows::Win32::System::Threading::{GetCurrentProcess, OpenProcessToken};
use windows::core::HSTRING;

/// What an allow entry takes besides its SID: its header and its mask.
const ACE_OVERHEAD: u32 = 8;
/// The kind of an allow entry.
const ACCESS_ALLOWED_ACE_TYPE: u8 = 0;

/// The three the folder lets in: this account, the system, administrators,
/// each SID in a buffer of its own that outlives every pointer into it.
struct Trustees {
    user: Vec<u64>,
    system: Vec<u32>,
    administrators: Vec<u32>,
}

impl Trustees {
    fn read() -> windows::core::Result<Trustees> {
        let mut trustees = Trustees {
            user: token_user()?,
            system: vec![0u32; SECURITY_MAX_SID_SIZE as usize / 4],
            administrators: vec![0u32; SECURITY_MAX_SID_SIZE as usize / 4],
        };
        well_known(WinLocalSystemSid, &mut trustees.system)?;
        well_known(WinBuiltinAdministratorsSid, &mut trustees.administrators)?;
        Ok(trustees)
    }

    /// The account's SID, then the system's and the administrators'.
    fn sids(&mut self) -> [PSID; 3] {
        // SAFETY: the token's user information starts its buffer, aligned
        // for it, and holds the SID it points into.
        let user = unsafe { (*self.user.as_ptr().cast::<TOKEN_USER>()).User.Sid };
        [user, PSID(self.system.as_mut_ptr().cast()), PSID(self.administrators.as_mut_ptr().cast())]
    }
}

/// Create the one folder `path`, its parent already there, open only to
/// this account, the system and administrators.
pub fn create_private_folder(path: &Path) -> Result<(), String> {
    let failed = |error: windows::core::Error| format!("{}: {error}", path.display());
    let mut trustees = Trustees::read().map_err(failed)?;
    let sids = trustees.sids();
    // SAFETY: each SID is valid and outlives the length read.
    let lengths: u32 = sids.iter().map(|sid| ACE_OVERHEAD + unsafe { GetLengthSid(*sid) }).sum();
    let needed = size_of::<ACL>() as u32 + lengths;
    let mut list = vec![0u32; needed.div_ceil(4) as usize];
    let acl = list.as_mut_ptr().cast::<ACL>();
    let mut descriptor = SECURITY_DESCRIPTOR::default();
    let handle = PSECURITY_DESCRIPTOR((&mut descriptor as *mut SECURITY_DESCRIPTOR).cast());
    // SAFETY: the list and the descriptor are owned here, aligned and sized
    // as the calls ask, and outlive the folder's creation that reads them.
    unsafe {
        InitializeAcl(acl, (list.len() * 4) as u32, ACL_REVISION).map_err(failed)?;
        for sid in sids {
            AddAccessAllowedAceEx(acl, ACL_REVISION, OBJECT_INHERIT_ACE | CONTAINER_INHERIT_ACE, FILE_ALL_ACCESS.0, sid)
                .map_err(failed)?;
        }
        InitializeSecurityDescriptor(handle, SECURITY_DESCRIPTOR_REVISION).map_err(failed)?;
        SetSecurityDescriptorDacl(handle, true, Some(acl), false).map_err(failed)?;
        SetSecurityDescriptorControl(handle, SE_DACL_PROTECTED, SE_DACL_PROTECTED).map_err(failed)?;
        let attributes = SECURITY_ATTRIBUTES {
            nLength: size_of::<SECURITY_ATTRIBUTES>() as u32,
            lpSecurityDescriptor: handle.0,
            bInheritHandle: false.into(),
        };
        CreateDirectoryW(&HSTRING::from(path.as_os_str()), Some(&attributes)).map_err(failed)
    }
}

/// This process's user, as the token holds it: a `TOKEN_USER` and the SID
/// after it, in one buffer.
fn token_user() -> windows::core::Result<Vec<u64>> {
    let mut token = HANDLE::default();
    // SAFETY: this process's own pseudo handle; the token is closed below.
    unsafe { OpenProcessToken(GetCurrentProcess(), TOKEN_QUERY, &mut token)? };
    let mut needed = 0u32;
    // SAFETY: an open token; the first call only reports the size, and the
    // second writes at most that many bytes into a buffer of that size.
    let read = unsafe {
        let _ = GetTokenInformation(token, TokenUser, None, 0, &mut needed);
        let mut buffer = vec![0u64; (needed as usize).div_ceil(8)];
        GetTokenInformation(token, TokenUser, Some(buffer.as_mut_ptr().cast()), (buffer.len() * 8) as u32, &mut needed)
            .map(|()| buffer)
    };
    // SAFETY: the token opened above, closed once.
    unsafe {
        let _ = CloseHandle(token);
    }
    read
}

/// The well-known SID `kind`, written into `room`.
fn well_known(kind: WELL_KNOWN_SID_TYPE, room: &mut [u32]) -> windows::core::Result<()> {
    let sid = PSID(room.as_mut_ptr().cast());
    let mut size = (room.len() * 4) as u32;
    // SAFETY: `room` holds the largest SID there is, and the size says so.
    unsafe { CreateWellKnownSid(kind, None, Some(sid), &mut size) }
}

/// Whether the folder at `path` carries the list `create_private_folder`
/// gives: protected, owned by this account, letting in no one but this
/// account, the system and administrators. A folder a run that died made is
/// told so apart from one somebody else made.
pub fn is_private_folder(path: &Path) -> bool {
    let Ok(mut trustees) = Trustees::read() else {
        return false;
    };
    let sids = trustees.sids();
    let name = HSTRING::from(path.as_os_str());
    let wanted = DACL_SECURITY_INFORMATION.0 | OWNER_SECURITY_INFORMATION.0;
    let mut needed = 0u32;
    // SAFETY: the first call reports the size, the second writes at most that
    // into a buffer of that size; every pointer read back points into it,
    // and each SID compared outlives the comparison.
    unsafe {
        let _ = GetFileSecurityW(&name, wanted, None, 0, &mut needed);
        let mut buffer = vec![0u64; (needed as usize).div_ceil(8)];
        let descriptor = PSECURITY_DESCRIPTOR(buffer.as_mut_ptr().cast());
        if needed == 0 || !GetFileSecurityW(&name, wanted, Some(descriptor), needed, &mut needed).as_bool() {
            return false;
        }
        let (mut control, mut revision) = (0u16, 0u32);
        let mut owner = PSID::default();
        let mut defaulted = BOOL::default();
        let (mut present, mut acl) = (BOOL::default(), std::ptr::null_mut::<ACL>());
        let read = GetSecurityDescriptorControl(descriptor, &mut control, &mut revision)
            .and_then(|()| GetSecurityDescriptorOwner(descriptor, &mut owner, &mut defaulted))
            .and_then(|()| GetSecurityDescriptorDacl(descriptor, &mut present, &mut acl, &mut defaulted));
        if read.is_err() || control & SE_DACL_PROTECTED.0 == 0 || !present.as_bool() || acl.is_null() {
            return false;
        }
        if EqualSid(owner, sids[0]).is_err() {
            return false;
        }
        (0..u32::from((*acl).AceCount)).all(|index| {
            let mut entry = std::ptr::null_mut::<core::ffi::c_void>();
            if GetAce(acl, index, &mut entry).is_err() {
                return false;
            }
            let entry = entry.cast::<ACCESS_ALLOWED_ACE>();
            let sid = PSID((&raw mut (*entry).SidStart).cast());
            (*entry).Header.AceType == ACCESS_ALLOWED_ACE_TYPE && sids.iter().any(|known| EqualSid(sid, *known).is_ok())
        })
    }
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::{create_private_folder, is_private_folder};

    #[test]
    fn a_private_folder_in_a_scratch_place_is_protected_and_this_account_writes_in_it() {
        let scratch = std::env::temp_dir().join(format!("hexway-private-folder-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&scratch);
        std::fs::create_dir_all(&scratch).expect("scratch");
        let folder = scratch.join("Hexway");
        create_private_folder(&folder).expect("created");
        assert!(folder.is_dir());
        assert!(is_private_folder(&folder), "its list is its own, and reads back as Setup's");
        assert!(!is_private_folder(&scratch), "a folder made the usual way inherits its list");
        assert!(!is_private_folder(&scratch.join("Gone")));
        std::fs::write(folder.join("probe"), b"x").expect("this account writes in it");
        assert!(create_private_folder(&folder).is_err(), "never over a folder already there");
        assert!(create_private_folder(&scratch.join("missing").join("Hexway")).is_err(), "never its parents");
        let _ = std::fs::remove_dir_all(&scratch);
    }
}
