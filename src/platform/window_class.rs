//! The one window class every Hexway window shares, registered once, and the
//! creator every Hexway window goes through, which keeps each one out of
//! DWM's peeks so a peek never fades Hexway's own surfaces.

// -- Std Imports --
use core::ffi::c_void;
use std::sync::OnceLock;

// -- Windows Imports --
use windows::Win32::Foundation::{HINSTANCE, HWND};
use windows::Win32::Graphics::Dwm::{DWMWA_EXCLUDED_FROM_PEEK, DwmSetWindowAttribute};
use windows::Win32::Graphics::Gdi::{BLACK_BRUSH, GetStockObject, HBRUSH};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::WindowsAndMessaging::{
    CS_HREDRAW, CS_VREDRAW, CreateWindowExW, IDC_ARROW, LoadCursorW, RegisterClassExW,
    WINDOW_EX_STYLE, WINDOW_STYLE, WNDCLASSEXW,
};
use windows::core::{BOOL, PCWSTR, w};

// -- Crate Imports --
use super::monitor::ScreenRectangle;
use super::mouse_activation::arm_new_bar;
use super::window::Window;
use super::window_procedure::window_procedure;
use super::window_roles::WindowRole;
use super::window_state::attach_window_state;
use super::{Error, most_recent_error_code};

// ############
// # Creation #
// ############

/// Create a window of the shared Hexway class at `placement` (physical
/// pixels) with the given styles, and attach its per-window state. Every
/// Hexway window shares the one class and window procedure; all but the
/// settings window are borderless `WS_POPUP`s.
pub(super) fn create_hexway_window(
    role: WindowRole,
    base_style: WINDOW_STYLE,
    extended_style: WINDOW_EX_STYLE,
    title: PCWSTR,
    placement: ScreenRectangle,
) -> Result<Window, Error> {
    ensure_window_class()?;
    let instance = module_instance()?;

    // SAFETY: a valid class name and instance; `placement` supplies the bounds.
    // `lpParam` is null: per-window state is attached after creation so message
    // handlers that run during CreateWindowExW simply see "no state yet".
    let creation = unsafe {
        CreateWindowExW(
            extended_style,
            HEXWAY_WINDOW_CLASS_NAME,
            title,
            base_style,
            placement.left,
            placement.top,
            placement.right - placement.left,
            placement.bottom - placement.top,
            None,
            None,
            Some(instance),
            None,
        )
    };

    let window = creation.map_err(|_| Error::WindowCreationFailed(most_recent_error_code()))?;
    exclude_from_peek(window);
    attach_window_state(window, role);
    if role == WindowRole::Bar {
        arm_new_bar(window);
    }
    Ok(Window { window })
}

/// Keep `window` out of every peek: a card's peek of another window and
/// Windows' own desktop peek leave it shown rather than fading it to glass.
/// A Windows that does not know the attribute ignores it.
fn exclude_from_peek(window: HWND) {
    let excluded = BOOL(1);
    // SAFETY: a window this thread just made; the call reads a value of the
    // size it names, owned here.
    unsafe {
        let _ = DwmSetWindowAttribute(
            window,
            DWMWA_EXCLUDED_FROM_PEEK,
            &excluded as *const BOOL as *const c_void,
            size_of::<BOOL>() as u32,
        );
    }
}

// ################
// # Window class #
// ################

pub(super) const HEXWAY_WINDOW_CLASS_NAME: PCWSTR = w!("HexwayBarWindow");
/// The same name, as `GetClassNameW` reads it back.
pub(super) const HEXWAY_WINDOW_CLASS: &str = "HexwayBarWindow";
static WINDOW_CLASS: OnceLock<Result<(), u32>> = OnceLock::new();

/// Register the window class once. Subsequent calls observe the cached result.
fn ensure_window_class() -> Result<(), Error> {
    match WINDOW_CLASS.get_or_init(register_window_class) {
        Ok(()) => Ok(()),
        Err(error_code) => Err(Error::WindowClassRegistrationFailed(*error_code)),
    }
}

fn register_window_class() -> Result<(), u32> {
    let instance = module_instance().map_err(|_| most_recent_error_code())?;
    // SAFETY: loading a standard system cursor; null name yields the default.
    let cursor = unsafe { LoadCursorW(None, IDC_ARROW) }.unwrap_or_default();
    // SAFETY: a stock object request; the handle is owned by the system.
    let background = HBRUSH(unsafe { GetStockObject(BLACK_BRUSH) }.0);

    let class = WNDCLASSEXW {
        cbSize: size_of::<WNDCLASSEXW>() as u32,
        style: CS_HREDRAW | CS_VREDRAW,
        lpfnWndProc: Some(window_procedure),
        hInstance: instance,
        hCursor: cursor,
        hbrBackground: background,
        lpszClassName: HEXWAY_WINDOW_CLASS_NAME,
        ..Default::default()
    };

    // SAFETY: `class` is fully initialized with a valid class name and procedure.
    let atom = unsafe { RegisterClassExW(&class) };
    if atom == 0 {
        return Err(most_recent_error_code());
    }
    Ok(())
}

fn module_instance() -> Result<HINSTANCE, Error> {
    // SAFETY: null module name returns the current process module handle.
    let module = unsafe { GetModuleHandleW(None) }
        .map_err(|_| Error::WindowCreationFailed(most_recent_error_code()))?;
    Ok(HINSTANCE(module.0))
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    #[test]
    fn every_window_made_is_kept_out_of_peeks_before_it_is_handed_out() {
        let source = include_str!("window_class.rs");
        let at = |text: &str| {
            source
                .find(text)
                .unwrap_or_else(|| panic!("{text} is gone from window_class.rs"))
        };
        let made = at("let window = creation.map_err");
        let excluded = at(&["exclude_from_peek", "(window);"].concat());
        let handed_out = at("Ok(Window { window })");
        assert!(made < excluded && excluded < handed_out);
        assert!(
            source.contains("DWMWA_EXCLUDED_FROM_PEEK,"),
            "the attribute asked for is the peek exclusion"
        );
    }
}
