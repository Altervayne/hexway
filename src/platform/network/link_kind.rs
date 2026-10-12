//! Whether a network connection is Wi-Fi or wired, without the WLAN API: its
//! adapter is matched against the interface table the throughput sampler
//! already reads, and an 802.11 interface is wireless.

// -- Windows Imports --
use windows::Win32::Foundation::NO_ERROR;
use windows::Win32::NetworkManagement::IpHelper::{FreeMibTable, GetIfTable2, IF_TYPE_IEEE80211, MIB_IF_TABLE2};
use windows::core::GUID;

// -- Crate Imports --
use super::LinkKind;

/// The kind of the interface whose identity is `adapter`, or `None` when no
/// interface has it.
pub(super) fn link_kind_of(adapter: GUID) -> Option<LinkKind> {
    let mut table_pointer: *mut MIB_IF_TABLE2 = std::ptr::null_mut();
    // SAFETY: `GetIfTable2` allocates the table and writes its address
    // through the out-pointer; on success it owns the block until freed.
    let query = unsafe { GetIfTable2(&mut table_pointer) };
    if query != NO_ERROR || table_pointer.is_null() {
        return None;
    }
    // SAFETY: on success the table holds `NumEntries` rows laid out from its
    // one-element `Table` array; only the matched row's type is copied out.
    let interface_type = unsafe {
        let table = &*table_pointer;
        let rows = std::slice::from_raw_parts(table.Table.as_ptr(), table.NumEntries as usize);
        rows.iter().find(|row| row.InterfaceGuid == adapter).map(|row| row.Type)
    };
    // SAFETY: the block `GetIfTable2` allocated above, freed once.
    unsafe {
        FreeMibTable(table_pointer as *const core::ffi::c_void);
    }
    interface_type.map(|interface_type| {
        if interface_type == IF_TYPE_IEEE80211 { LinkKind::Wireless } else { LinkKind::Wired }
    })
}
