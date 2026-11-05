//! The controls inside another app's window, read through UI Automation:
//! from the window, a descent through the elements holding a point, to the
//! deepest one. `ElementFromPoint` would hit-test the live desktop and find
//! the overlay over it, so the descent starts from the window the frozen
//! list names, with each level's children and their rectangles, names and
//! roles fetched in one round trip. Every call is bounded: a connection and
//! a transaction timeout, a cap on the levels and on the whole descent, and
//! the worker's stop flag between levels, so a hung or elevated app costs
//! its timeout and gives nothing. One client serves every descent of the
//! worker that made it, in the multithreaded apartment, and goes with the
//! reader that holds it; no COM type leaves this file.

// -- Std Imports --
use std::fmt::{self, Display, Formatter};
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

// -- Windows Imports --
use windows::Win32::Foundation::HWND;
use windows::Win32::System::Com::{CLSCTX_INPROC_SERVER, CoCreateInstance};
use windows::Win32::UI::Accessibility::{
    CUIAutomation8, IUIAutomation2, IUIAutomationCacheRequest, IUIAutomationElement, TreeScope,
    TreeScope_Children, TreeScope_Element, UIA_BoundingRectanglePropertyId, UIA_ControlTypePropertyId,
    UIA_IsOffscreenPropertyId, UIA_LocalizedControlTypePropertyId, UIA_NamePropertyId,
};

// -- Crate Imports --
use super::monitor::ScreenRectangle;

/// How long UI Automation waits to reach an app, and for one answer from
/// it, in milliseconds.
const CONNECTION_TIMEOUT: u32 = 250;
const TRANSACTION_TIMEOUT: u32 = 500;
/// The most levels a descent goes down, and the longest it may take.
const DEEPEST_LEVEL: usize = 32;
const DESCENT_LIMIT: Duration = Duration::from_secs(1);

/// One element holding the point: where it is on the desktop, in physical
/// pixels, its accessible name, UI Automation's number for its control type
/// and its role in Windows' words, the words empty when the app gives none.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FoundElement {
    pub bounds: ScreenRectangle,
    pub name: String,
    pub control_type: i32,
    pub role: String,
}

/// Why no element was read.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ElementsError(pub i32);

impl Display for ElementsError {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        write!(formatter, "UI Automation could not read the window (error 0x{:08X})", self.0)
    }
}

fn failed(error: windows::core::Error) -> ElementsError {
    ElementsError(error.code().0)
}

/// A UI Automation client with its timeouts set, and the cache request every
/// descent fetches with. Neither leaves the thread that made them.
struct ElementsClient {
    automation: IUIAutomation2,
    cache: IUIAutomationCacheRequest,
}

impl ElementsClient {
    fn open() -> Result<ElementsClient, ElementsError> {
        // SAFETY: the client and its cache request are made on this thread,
        // which is in the multithreaded apartment, and used only here.
        unsafe {
            let automation: IUIAutomation2 = CoCreateInstance(&CUIAutomation8, None, CLSCTX_INPROC_SERVER).map_err(failed)?;
            automation.SetConnectionTimeout(CONNECTION_TIMEOUT).map_err(failed)?;
            automation.SetTransactionTimeout(TRANSACTION_TIMEOUT).map_err(failed)?;
            let cache = automation.CreateCacheRequest().map_err(failed)?;
            let properties = [
                UIA_BoundingRectanglePropertyId,
                UIA_IsOffscreenPropertyId,
                UIA_NamePropertyId,
                UIA_ControlTypePropertyId,
                UIA_LocalizedControlTypePropertyId,
            ];
            for property in properties {
                cache.AddProperty(property).map_err(failed)?;
            }
            cache.SetTreeScope(TreeScope(TreeScope_Element.0 | TreeScope_Children.0)).map_err(failed)?;
            Ok(ElementsClient { automation, cache })
        }
    }

    /// The elements inside `window` that hold the point at `x`, `y`,
    /// outermost first, the window itself left out. An app that does not
    /// answer, or that runs above Hexway's rights, gives what was read before
    /// it stopped, or an error. `stop` is checked between levels.
    fn elements_at(&self, window: isize, (x, y): (i32, i32), stop: &AtomicBool) -> Result<Vec<FoundElement>, ElementsError> {
        let started = Instant::now();
        let handle = HWND(window as *mut core::ffi::c_void);
        // SAFETY: calls on this thread's client, bounded by its timeouts; the
        // window handle is only passed to UI Automation, which checks it.
        let mut level = unsafe { self.automation.ElementFromHandleBuildCache(handle, &self.cache) }.map_err(failed)?;
        let mut found = Vec::new();
        while found.len() < DEEPEST_LEVEL && started.elapsed() < DESCENT_LIMIT && !stop.load(Ordering::SeqCst) {
            // SAFETY: `level` was read on this thread.
            let Some((child, element)) = (unsafe { child_holding(&level, (x, y)) }) else {
                break;
            };
            found.push(element);
            // SAFETY: `child` and the cache request were made on this thread.
            match unsafe { descend(&child, &self.cache) } {
                Some(next) => level = next,
                None => break,
            }
        }
        Ok(found)
    }
}

/// A reader of the elements inside a window under a point, for one worker
/// thread: its client is opened at the first read, kept for the next, and
/// released with the reader. Made and dropped on the worker, inside its
/// multithreaded apartment.
pub fn element_reader() -> impl FnMut(isize, (i32, i32), &AtomicBool) -> Result<Vec<FoundElement>, ElementsError> {
    let mut client: Option<ElementsClient> = None;
    move |window: isize, point: (i32, i32), stop: &AtomicBool| {
        if client.is_none() {
            client = Some(ElementsClient::open()?);
        }
        client.as_ref().map_or(Ok(Vec::new()), |client| client.elements_at(window, point, stop))
    }
}

/// The smallest of `parent`'s cached children that holds the point and is
/// on screen, with what it is.
///
/// # Safety
///
/// `parent` was read on this thread.
unsafe fn child_holding(parent: &IUIAutomationElement, (x, y): (i32, i32)) -> Option<(IUIAutomationElement, FoundElement)> {
    // SAFETY: cached reads on this thread's elements; no call leaves the
    // process.
    unsafe {
        let children = parent.GetCachedChildren().ok()?;
        let mut best: Option<(IUIAutomationElement, FoundElement, i64)> = None;
        for index in 0..children.Length().unwrap_or(0) {
            let Ok(child) = children.GetElement(index) else {
                continue;
            };
            let Ok(rect) = child.CachedBoundingRectangle() else {
                continue;
            };
            let holds = rect.left <= x && x < rect.right && rect.top <= y && y < rect.bottom;
            if !holds || child.CachedIsOffscreen().is_ok_and(|offscreen| offscreen.as_bool()) {
                continue;
            }
            let size = i64::from(rect.right - rect.left) * i64::from(rect.bottom - rect.top);
            if best.as_ref().is_some_and(|(_, _, smallest)| *smallest <= size) {
                continue;
            }
            let bounds = ScreenRectangle { left: rect.left, top: rect.top, right: rect.right, bottom: rect.bottom };
            let name = child.CachedName().map(|name| name.to_string()).unwrap_or_default();
            let control_type = child.CachedControlType().map_or(0, |control_type| control_type.0);
            let role = child.CachedLocalizedControlType().map(|role| role.to_string()).unwrap_or_default();
            best = Some((child, FoundElement { bounds, name, control_type, role }, size));
        }
        best.map(|(child, found, _)| (child, found))
    }
}

/// `element` with its children cached: one round trip to its app.
///
/// # Safety
///
/// `element` and `cache` were made on this thread.
unsafe fn descend(element: &IUIAutomationElement, cache: &IUIAutomationCacheRequest) -> Option<IUIAutomationElement> {
    // SAFETY: a call on this thread's element, bounded by the client's
    // transaction timeout.
    unsafe { element.BuildUpdatedCache(cache).ok() }
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::{ElementsError, element_reader};
    use crate::platform::ComApartment;
    use std::sync::atomic::AtomicBool;
    use windows::Win32::UI::WindowsAndMessaging::GetDesktopWindow;

    #[test]
    fn the_error_names_its_code() {
        assert_eq!(ElementsError(-2147024891).to_string(), "UI Automation could not read the window (error 0x80070005)");
    }

    #[test]
    #[ignore = "reads the apps' windows on the desktop through UI Automation; run by hand"]
    fn the_real_client_descends_from_the_desktop_window_to_ever_smaller_elements() {
        let _apartment = ComApartment::enter_multithreaded();
        // SAFETY: reads the desktop window's handle.
        let desktop = unsafe { GetDesktopWindow() }.0 as isize;
        let mut elements_at = element_reader();
        let read = elements_at(desktop, (100, 100), &AtomicBool::new(false)).expect("UI Automation answers");
        assert!(!read.is_empty(), "some window holds the point");
        for found in &read {
            let bounds = found.bounds;
            assert!(bounds.left <= 100 && 100 < bounds.right && bounds.top <= 100 && 100 < bounds.bottom, "{bounds:?}");
        }
        let stopped = elements_at(desktop, (100, 100), &AtomicBool::new(true)).expect("UI Automation answers");
        assert!(stopped.is_empty(), "a stop asked before the descent reads no level");
    }
}
