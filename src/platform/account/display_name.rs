//! The signed-in account's display name, the one the Windows Start menu
//! shows, never the sign-in address. The steps, in order: the documented
//! display name for an account of this PC; the sign-in screen's cached name,
//! only while the last sign-in it names is this account's; the documented
//! name of a domain or Entra account, which may ask a domain controller and so
//! is read at startup only. A candidate that is empty or holds `@` falls to
//! the next step. The user name is the caller's last resort, not a step here.
//! Blocking: the imagery worker reads it, never the UI thread.

// -- Windows Imports --
use windows::Win32::Security::Authentication::Identity::{
    EXTENDED_NAME_FORMAT, GetUserNameExW, NameDisplay, NameSamCompatible,
};
use windows::Win32::System::SystemInformation::{ComputerNameNetBIOS, GetComputerNameExW};
use windows::core::PWSTR;

// -- Crate Imports --
use crate::platform::registry_read::{Hive, text};
use super::user_sid::current_user_sid;

/// The room for a name, in characters; a longer one is read in a second call.
const NAME_ROOM: usize = 256;
/// Where the sign-in screen keeps the last sign-in.
const LOGON_UI_KEY: &str = "SOFTWARE\\Microsoft\\Windows\\CurrentVersion\\Authentication\\LogonUI";

/// Which steps a read takes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NameSteps {
    /// Every step: at startup.
    Startup,
    /// The local steps only, which never wait on the network: at each open.
    Local,
}

/// The display name the steps find, or `None` when none of them gives one.
pub fn read_display_name(steps: NameSteps) -> Option<String> {
    let this_pc = is_account_of_this_pc();
    let mut candidates = Vec::new();
    if this_pc {
        candidates.push(user_name(NameDisplay));
    }
    candidates.push(sign_in_screen_name());
    if !this_pc && steps == NameSteps::Startup {
        candidates.push(user_name(NameDisplay));
    }
    pick_display_name(candidates)
}

/// The first candidate that can show: trimmed, not empty, and holding no `@`,
/// so a sign-in address never shows as a name.
pub fn pick_display_name(candidates: impl IntoIterator<Item = Option<String>>) -> Option<String> {
    candidates
        .into_iter()
        .flatten()
        .map(|candidate| candidate.trim().to_owned())
        .find(|candidate| !candidate.is_empty() && !candidate.contains('@'))
}

/// Whether the account belongs to this PC: its domain is the computer's own
/// name. Both reads are local.
fn is_account_of_this_pc() -> bool {
    let (Some(account), Some(computer)) = (user_name(NameSamCompatible), computer_name()) else {
        return false;
    };
    account
        .split_once('\\')
        .is_some_and(|(domain, _)| domain.eq_ignore_ascii_case(&computer))
}

/// The sign-in screen's name for the last sign-in, while that sign-in was
/// this account's.
fn sign_in_screen_name() -> Option<String> {
    let last = text(Hive::Machine, LOGON_UI_KEY, "LastLoggedOnUserSID")?;
    let own = current_user_sid()?;
    if !last.trim().eq_ignore_ascii_case(&own) {
        return None;
    }
    text(Hive::Machine, LOGON_UI_KEY, "LastLoggedOnDisplayName")
}

/// The account as Windows names it in a task: `DOMAIN\user`.
pub(in crate::platform) fn account_name() -> Option<String> {
    user_name(NameSamCompatible)
}

/// The account's name in `format`, or `None` when Windows has none.
fn user_name(format: EXTENDED_NAME_FORMAT) -> Option<String> {
    let mut room = NAME_ROOM;
    for _ in 0..2 {
        let mut buffer = vec![0u16; room];
        let mut size = room as u32;
        // SAFETY: the buffer holds `size` characters, which the call writes at
        // most; on a short buffer it sets `size` to the room it needs.
        let read = unsafe { GetUserNameExW(format, Some(PWSTR(buffer.as_mut_ptr())), &mut size) };
        if read {
            let length = (size as usize).min(room);
            return Some(String::from_utf16_lossy(&buffer[..length]));
        }
        if size as usize <= room {
            return None;
        }
        room = size as usize + 1;
    }
    None
}

/// This computer's NetBIOS name.
fn computer_name() -> Option<String> {
    let mut buffer = [0u16; NAME_ROOM];
    let mut size = NAME_ROOM as u32;
    // SAFETY: the buffer holds `size` characters, which the call writes at
    // most.
    unsafe { GetComputerNameExW(ComputerNameNetBIOS, Some(PWSTR(buffer.as_mut_ptr())), &mut size) }.ok()?;
    let length = (size as usize).min(NAME_ROOM);
    Some(String::from_utf16_lossy(&buffer[..length]))
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::pick_display_name;

    #[test]
    fn the_first_name_that_can_show_wins_and_an_address_never_does() {
        let some = |text: &str| Some(text.to_owned());
        assert_eq!(pick_display_name([some("Ada Lovelace"), some("Other")]), some("Ada Lovelace"));
        assert_eq!(pick_display_name([None, some("  "), some("ada@example.com"), some(" Ada ")]), some("Ada"));
        assert_eq!(pick_display_name([some(""), some("x@y")]), None);
        assert_eq!(pick_display_name(Vec::<Option<String>>::new()), None);
    }
}
