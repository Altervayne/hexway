//! The dispatcher queue Windows' compositor needs on any thread that calls
//! it. It works through a hidden window of its own, on the message loop the
//! thread already runs. Its
//! one entry point is looked up when it is first needed rather than imported,
//! so a Hexway without glass never loads its library.

// -- Std Imports --
use std::ffi::c_void;

// -- Windows Imports --
use windows::System::{DispatcherQueue, DispatcherQueueController};
use windows::Win32::System::LibraryLoader::{GetProcAddress, LOAD_LIBRARY_SEARCH_SYSTEM32, LoadLibraryExW};
use windows::Win32::System::WinRT::{DQTAT_COM_STA, DQTYPE_THREAD_CURRENT, DispatcherQueueOptions};
use windows::core::{HRESULT, Interface, s, w};

/// `CreateDispatcherQueueController`, as coremessaging.dll exports it.
type CreateController = unsafe extern "system" fn(DispatcherQueueOptions, *mut *mut c_void) -> HRESULT;

/// The thread's dispatcher queue.
pub struct ThreadQueue {
    /// Held so the queue stays, and only let go at the end: its shutdown
    /// completes through the message loop, which has ended by then, so
    /// nothing asks for it or waits on it. `None` on a thread whose queue
    /// someone else made.
    _controller: Option<DispatcherQueueController>,
}

impl ThreadQueue {
    /// Join this thread's queue, made when it has none.
    pub fn join() -> windows::core::Result<ThreadQueue> {
        if DispatcherQueue::GetForCurrentThread().is_ok() {
            return Ok(ThreadQueue { _controller: None });
        }
        // SAFETY: a system library by its name, from the system folder alone.
        let library = unsafe { LoadLibraryExW(w!("coremessaging.dll"), None, LOAD_LIBRARY_SEARCH_SYSTEM32) }?;
        // SAFETY: a library just loaded, never freed, and a terminated name.
        let address = unsafe { GetProcAddress(library, s!("CreateDispatcherQueueController")) }
            .ok_or_else(windows::core::Error::from_thread)?;
        // SAFETY: the export has this signature on every Windows that has it.
        let create: CreateController = unsafe { std::mem::transmute(address) };
        let options = DispatcherQueueOptions {
            dwSize: size_of::<DispatcherQueueOptions>() as u32,
            threadType: DQTYPE_THREAD_CURRENT,
            apartmentType: DQTAT_COM_STA,
        };
        let mut controller = std::ptr::null_mut();
        // SAFETY: options that say their own size, and an out pointer that,
        // on success, holds one reference this value takes over.
        let controller = unsafe {
            create(options, &mut controller).ok()?;
            DispatcherQueueController::from_raw(controller)
        };
        Ok(ThreadQueue { _controller: Some(controller) })
    }
}
