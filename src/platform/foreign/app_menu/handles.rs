//! Another program's menus by their handle bits, read with `GetMenu` and
//! `GetMenuItemInfoW`. Nothing here sends a message.

// -- Std Imports --
use std::ffi::c_void;
use std::mem::size_of;

// -- Windows Imports --
use windows::Win32::UI::WindowsAndMessaging::{
    GetMenu, GetMenuInfo, GetMenuItemCount, GetMenuItemInfoW, HMENU, MENUINFO, MENUITEMINFOW, MFS_CHECKED, MFS_DISABLED, MFT_OWNERDRAW,
    MFT_SEPARATOR, MIIM_FTYPE, MIIM_ID, MIIM_STATE, MIIM_STRING, MIIM_SUBMENU, MIM_STYLE, MNS_NOTIFYBYPOS,
};
use windows::core::PWSTR;

// -- Crate Imports --
use super::super::foreign_window::ForeignWindow;
use super::tree::{MenuEntry, Menus};

/// The longest words read of an entry; longer ones are cut here.
const LONGEST: usize = 512;

fn menu_of(bits: isize) -> HMENU {
    HMENU(bits as *mut c_void)
}

/// The menu bar of `window`, by its handle bits.
pub(super) fn menu_bar(window: ForeignWindow) -> Option<isize> {
    // SAFETY: reads which menu any window has.
    let menu = unsafe { GetMenu(window.handle()) };
    // SAFETY: counts the entries of any handle; a child window's number, which
    // `GetMenu` gives in a menu's place, is no menu and counts below 0.
    let is_menu = !menu.is_invalid() && unsafe { GetMenuItemCount(Some(menu)) } >= 0;
    is_menu.then_some(menu.0 as isize)
}

/// Whether `bar` asks for the place of a chosen entry, not its number.
pub(super) fn wants_places(bar: isize) -> bool {
    let mut info = MENUINFO { cbSize: size_of::<MENUINFO>() as u32, fMask: MIM_STYLE, ..Default::default() };
    // SAFETY: a record of the size it says, on any handle.
    let read = unsafe { GetMenuInfo(menu_of(bar), &mut info) };
    read.is_ok() && info.dwStyle.0 & MNS_NOTIFYBYPOS.0 != 0
}

/// The menus of other programs.
pub(super) struct ForeignMenus;

impl Menus for ForeignMenus {
    fn count(&self, menu: isize) -> Option<usize> {
        // SAFETY: counts the entries of any handle, -1 for no menu.
        usize::try_from(unsafe { GetMenuItemCount(Some(menu_of(menu))) }).ok()
    }

    fn entry(&self, menu: isize, place: usize) -> Option<MenuEntry> {
        let mut buffer = [0u16; LONGEST];
        let mut info = MENUITEMINFOW {
            cbSize: size_of::<MENUITEMINFOW>() as u32,
            fMask: MIIM_FTYPE | MIIM_STATE | MIIM_ID | MIIM_SUBMENU | MIIM_STRING,
            dwTypeData: PWSTR(buffer.as_mut_ptr()),
            cch: LONGEST as u32,
            ..Default::default()
        };
        // SAFETY: a record of the size it says, with a buffer of the length
        // given that outlives the call.
        unsafe { GetMenuItemInfoW(menu_of(menu), u32::try_from(place).ok()?, true, &mut info) }.ok()?;
        let is = |kind| info.fType.0 & kind != 0;
        let length = (info.cch as usize).min(LONGEST - 1);
        Some(MenuEntry {
            words: String::from_utf16_lossy(&buffer[..length]),
            separator: is(MFT_SEPARATOR.0),
            owner_drawn: is(MFT_OWNERDRAW.0),
            ticked: info.fState.0 & MFS_CHECKED.0 != 0,
            disabled: info.fState.0 & MFS_DISABLED.0 != 0,
            command: info.wID,
            submenu: (!info.hSubMenu.is_invalid()).then_some(info.hSubMenu.0 as isize),
            children: Vec::new(),
        })
    }
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::super::tree::{Menus, read};
    use super::{ForeignMenus, LONGEST, menu_of, menu_bar, wants_places};
    use crate::platform::ForeignWindow;
    use windows::Win32::UI::WindowsAndMessaging::{
        AppendMenuW, CreateMenu, CreatePopupMenu, DestroyMenu, HMENU, MF_CHECKED, MF_DISABLED, MF_POPUP, MF_SEPARATOR, MF_STRING,
    };
    use windows::core::HSTRING;

    struct Owned(HMENU);

    impl Drop for Owned {
        fn drop(&mut self) {
            // SAFETY: the menu this test made, destroyed once with its own.
            let _ = unsafe { DestroyMenu(self.0) };
        }
    }

    #[test]
    fn a_real_menu_reads_whole_and_a_handle_that_is_none_holds_nothing() {
        // SAFETY: menus of this process alone, shown nowhere.
        let bar = unsafe {
            let (bar, file) = (CreateMenu().expect("a menu"), CreatePopupMenu().expect("a menu"));
            let long = HSTRING::from("x".repeat(LONGEST * 2));
            AppendMenuW(file, MF_STRING | MF_CHECKED, 7, &HSTRING::from("&Open\tCtrl+O")).expect("appends");
            AppendMenuW(file, MF_SEPARATOR, 0, None).expect("appends");
            AppendMenuW(file, MF_STRING | MF_DISABLED, 8, &long).expect("appends");
            AppendMenuW(bar, MF_POPUP, file.0 as usize, &HSTRING::from("&File")).expect("appends");
            Owned(bar)
        };
        let (entries, cut) = read(&ForeignMenus, bar.0.0 as isize, &|| false);
        assert!(!cut && entries.len() == 1 && entries[0].words == "&File" && entries[0].submenu.is_some());
        let [open, rule, long] = &entries[0].children[..] else { panic!("three entries") };
        assert!(open.words == "&Open\tCtrl+O" && open.ticked && !open.disabled && open.command == 7);
        assert!(rule.separator && long.disabled && long.words.len() == LONGEST - 1);
        assert!(!wants_places(bar.0.0 as isize));
        assert_eq!(ForeignMenus.count(0), None);
        assert!(menu_of(0).is_invalid() && menu_bar(ForeignWindow::for_test(0, 1)).is_none());
    }
}
