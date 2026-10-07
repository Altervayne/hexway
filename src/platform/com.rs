//! The COM apartment a thread enters before it touches the shell. The UI thread
//! enters a single-threaded apartment first thing in `main`, before any worker
//! starts, so it is the process's main apartment: objects that declare no
//! threading model are created there, on the one thread that pumps messages.
//! Each shell worker enters its own. Leaving the apartment is the guard's drop,
//! so it runs after every COM object of the scope it guards.

// -- Std Imports --
use std::marker::PhantomData;

// -- Windows Imports --
use windows::Win32::Foundation::RPC_E_CHANGED_MODE;
use windows::Win32::System::Com::{
    COINIT_APARTMENTTHREADED, COINIT_DISABLE_OLE1DDE, CoInitializeEx, CoUninitialize,
};

// #################
// # COM apartment #
// #################

/// A thread's membership of a single-threaded COM apartment. Not `Send`: it
/// can only leave on the thread that entered.
pub struct ComApartment {
    /// Whether this guard owes a `CoUninitialize`.
    entered: bool,
    _not_send: PhantomData<*const ()>,
}

impl ComApartment {
    /// Enter a single-threaded apartment on this thread. Never fatal: a thread
    /// already in a multithreaded apartment owes nothing and is reported, and
    /// whatever needs COM there reports its own failure later.
    pub fn enter_single_threaded() -> ComApartment {
        // SAFETY: initialises COM for this thread only; the matching
        // `CoUninitialize` runs in `drop`, on this thread.
        let result =
            unsafe { CoInitializeEx(None, COINIT_APARTMENTTHREADED | COINIT_DISABLE_OLE1DDE) };
        // `S_OK` and `S_FALSE` (already initialised) both owe one uninitialise.
        let entered = result.is_ok();
        if result == RPC_E_CHANGED_MODE {
            eprintln!(
                "hexway: this thread is already in another COM apartment; shell features may \
                 be unavailable"
            );
        } else if !entered {
            eprintln!(
                "hexway: COM could not start on this thread (hresult 0x{:08X}); shell features \
                 are unavailable",
                result.0 as u32
            );
        }
        ComApartment {
            entered,
            _not_send: PhantomData,
        }
    }
}

impl Drop for ComApartment {
    fn drop(&mut self) {
        if self.entered {
            // SAFETY: balances the successful `CoInitializeEx` of
            // `enter_single_threaded`, on the same thread (the guard is not
            // `Send`).
            unsafe { CoUninitialize() };
        }
    }
}
