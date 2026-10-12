//! The COM apartment a thread enters before it touches the shell. The UI thread
//! enters a single-threaded apartment first thing in `main`, before any worker
//! starts, so it is the process's main apartment: objects that declare no
//! threading model are created there, on the one thread that pumps messages.
//! Each shell worker enters its own. The sound and media workers enter the
//! multithreaded apartment instead: Core Audio's session manager and WinRT's
//! media sessions want it, and their callbacks then arrive on any thread with
//! no pump to wait for. Leaving the apartment is the guard's drop, so it runs
//! after every COM object of the scope it guards. OLE, which drop targets
//! need, is entered on the UI thread inside its apartment.

// -- Std Imports --
use std::marker::PhantomData;

// -- Windows Imports --
use windows::Win32::Foundation::RPC_E_CHANGED_MODE;
use windows::Win32::System::Com::{
    COINIT, COINIT_APARTMENTTHREADED, COINIT_DISABLE_OLE1DDE, COINIT_MULTITHREADED, CoInitializeEx,
    CoUninitialize,
};
use windows::Win32::System::Ole::{OleInitialize, OleUninitialize};

// #################
// # COM apartment #
// #################

/// A thread's membership of a COM apartment. Not `Send`: it can only leave on
/// the thread that entered.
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
        Self::enter(COINIT_APARTMENTTHREADED | COINIT_DISABLE_OLE1DDE)
    }

    /// Enter the process's multithreaded apartment on this thread. Never
    /// fatal, as above.
    pub fn enter_multithreaded() -> ComApartment {
        Self::enter(COINIT_MULTITHREADED | COINIT_DISABLE_OLE1DDE)
    }

    fn enter(model: COINIT) -> ComApartment {
        // SAFETY: initialises COM for this thread only; the matching
        // `CoUninitialize` runs in `drop`, on this thread.
        let result = unsafe { CoInitializeEx(None, model) };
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
            // SAFETY: balances the successful `CoInitializeEx` of `enter`, on
            // the same thread (the guard is not `Send`).
            unsafe { CoUninitialize() };
        }
    }
}

// ###############
// # OLE session #
// ###############

/// OLE on the UI thread, which the bars' drop targets need. Entered after the
/// thread's single-threaded apartment and left before it: its guard is
/// declared after the apartment's, so it leaves first, once every drop
/// target is revoked.
pub struct OleSession {
    entered: bool,
    _not_send: PhantomData<*const ()>,
}

impl OleSession {
    /// Enter OLE on this thread. Never fatal: without it the bars take no
    /// drags, and say so.
    pub fn enter() -> OleSession {
        // SAFETY: initialises OLE for this thread, already a single-threaded
        // apartment; the matching `OleUninitialize` runs in `drop`, here.
        let entered = unsafe { OleInitialize(None) }.is_ok();
        if !entered {
            eprintln!("hexway: OLE could not start; dragging a file over the bar does nothing");
        }
        OleSession {
            entered,
            _not_send: PhantomData,
        }
    }
}

impl Drop for OleSession {
    fn drop(&mut self) {
        if self.entered {
            // SAFETY: balances the successful `OleInitialize` of `enter`, on
            // the same thread (the guard is not `Send`).
            unsafe { OleUninitialize() };
        }
    }
}
