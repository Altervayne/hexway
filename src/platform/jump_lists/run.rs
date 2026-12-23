//! Running a jump list item as Windows does: its default verb, through the
//! context menu of the shell item or of the link object, never by executing
//! its target. Invoked without UI, so an item that is gone reports it rather
//! than raising the shell's own dialog. Called on the launcher worker inside
//! the click's foreground right, so what opens comes to the front. The trace
//! says how each run went: the kind of item, the verb found and the HRESULT,
//! never a title or a path.

// -- Windows Imports --
use windows::Win32::Foundation::ERROR_CANCELLED;
use windows::Win32::UI::Shell::{
    BHID_SFUIObject, CMF_DEFAULTONLY, CMINVOKECOMMANDINFO, CMINVOKECOMMANDINFOEX, GCS_VERBA, IContextMenu,
};
use windows::Win32::UI::WindowsAndMessaging::{
    CreatePopupMenu, DestroyMenu, GMDI_USEDISABLED, GetMenuDefaultItem, HMENU, SW_SHOWNORMAL,
};
use windows::core::{HRESULT, Interface, PCSTR, PCWSTR, PSTR};

// -- Crate Imports --
use super::custom::load_link;
use super::recent::shell_item;
use crate::jump::JumpTarget;
use crate::platform::launch_environment::refresh_launch_environment;
use crate::platform::trace_jump_list;

/// The command ids the menu is asked to use.
const FIRST_COMMAND: u32 = 1;
const LAST_COMMAND: u32 = 0x7FFF;
/// The verb is passed as UTF-16, and the shell shows no UI of its own.
const CMIC_MASK_UNICODE: u32 = 0x0000_4000;
const CMIC_MASK_FLAG_NO_UI: u32 = 0x0000_0400;
/// `GetMenuDefaultItem`'s answer for a menu with no default.
const NO_DEFAULT: u32 = u32::MAX;
/// The room for a verb's canonical name.
const VERB_ROOM: usize = 64;

/// How running an item went.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum JumpRun {
    Ran,
    /// The person declined what it asked, such as an elevation prompt.
    Declined,
    /// It could not run: it is gone, or has no default verb.
    Failed,
}

/// Run `target`'s default verb, with the variables Windows holds now.
pub fn run_jump_item(target: &JumpTarget) -> JumpRun {
    refresh_launch_environment();
    let kind = match target {
        JumpTarget::Item(_) => "item",
        JumpTarget::Link(_) => "link",
    };
    // SAFETY: COM calls on the launcher's apartment; the popup menu is
    // destroyed once on every path after it is made.
    unsafe {
        let menu: windows::core::Result<IContextMenu> = match target {
            JumpTarget::Item(bytes) => match shell_item(bytes) {
                Some(item) => item.BindToHandler(None, &BHID_SFUIObject),
                None => Err(windows::core::Error::empty()),
            },
            JumpTarget::Link(bytes) => match load_link(bytes) {
                Some(link) => link.cast(),
                None => Err(windows::core::Error::empty()),
            },
        };
        let menu = match menu {
            Ok(menu) => menu,
            Err(error) => {
                trace_jump_list(|| format!("run {kind}: no context menu (0x{:08X})", error.code().0 as u32));
                return JumpRun::Failed;
            }
        };
        let Ok(popup) = CreatePopupMenu() else {
            return JumpRun::Failed;
        };
        let ran = invoke_default(&menu, popup, kind);
        let _ = DestroyMenu(popup);
        ran
    }
}

/// Fill `popup` with the default verb of `menu` and invoke it.
///
/// # Safety
/// COM must be entered on this thread, and `popup` a live menu.
unsafe fn invoke_default(menu: &IContextMenu, popup: HMENU, kind: &str) -> JumpRun {
    // SAFETY: the menu is filled and read on this thread; the verb's buffer
    // and the command structure outlive the calls that read them.
    unsafe {
        let filled = menu.QueryContextMenu(popup, 0, FIRST_COMMAND, LAST_COMMAND, CMF_DEFAULTONLY);
        let command = GetMenuDefaultItem(popup, 0, GMDI_USEDISABLED);
        if filled.is_err() || command == NO_DEFAULT || command < FIRST_COMMAND {
            trace_jump_list(|| format!("run {kind}: no default verb (0x{:08X})", filled.0 as u32));
            return JumpRun::Failed;
        }
        // The verb by its offset from the first command, as the menu numbers
        // it.
        let offset = (command - FIRST_COMMAND) as usize;
        let mut verb = [0u8; VERB_ROOM];
        let named = menu.GetCommandString(offset, GCS_VERBA, None, PSTR(verb.as_mut_ptr()), VERB_ROOM as u32);
        let length = verb.iter().position(|byte| *byte == 0).unwrap_or(VERB_ROOM);
        let verb = if named.is_ok() { String::from_utf8_lossy(&verb[..length]).into_owned() } else { String::new() };
        let info = CMINVOKECOMMANDINFOEX {
            cbSize: size_of::<CMINVOKECOMMANDINFOEX>() as u32,
            fMask: CMIC_MASK_UNICODE | CMIC_MASK_FLAG_NO_UI,
            lpVerb: PCSTR(offset as *const u8),
            lpVerbW: PCWSTR(offset as *const u16),
            nShow: SW_SHOWNORMAL.0,
            ..CMINVOKECOMMANDINFOEX::default()
        };
        let invoked = menu.InvokeCommand(&info as *const CMINVOKECOMMANDINFOEX as *const CMINVOKECOMMANDINFO);
        let code = invoked.as_ref().err().map_or(HRESULT(0), windows::core::Error::code);
        trace_jump_list(|| format!("run {kind}: verb {offset} '{verb}', 0x{:08X}", code.0 as u32));
        match code {
            HRESULT(0) => JumpRun::Ran,
            code if code == HRESULT::from_win32(ERROR_CANCELLED.0) => JumpRun::Declined,
            _ => JumpRun::Failed,
        }
    }
}
