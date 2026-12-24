//! Windows' own word on effects, through WinRT: `UISettings` for
//! "Transparency effects" and `CompositionCapabilities` for the compositor.
//! Each is opened when first read and opened again after it failed, and its
//! change event only asks for another reading, from whatever thread it comes
//! on. Both handlers are removed on drop. The compositor answers only a
//! thread that has a dispatcher queue, and tells its changes through it.

// -- Windows Imports --
use windows::Foundation::TypedEventHandler;
use windows::UI::Composition::CompositionCapabilities;
use windows::UI::ViewManagement::UISettings;
use windows::Win32::Foundation::HWND;
use windows::Win32::System::WinRT::Composition::ICompositionCapabilitiesInteropFactory;
use windows::Win32::System::WinRT::RoActivateInstance;
use windows::core::{HSTRING, Interface, RuntimeName};

// -- Crate Imports --
use super::ask_queue::{Ask, Asker};
use super::effects_watch::{EffectsReading, EffectsRefused, EffectsReport, EffectsSource};
use super::thread_queue::ThreadQueue;

/// The two objects, on the watch's thread, each with its change handler's
/// token when Windows took one.
pub(super) struct WindowsEffects {
    /// The bits of the window the compositor is asked about.
    window: isize,
    changes: Asker,
    settings: Option<(UISettings, Option<i64>)>,
    capabilities: Option<(CompositionCapabilities, Option<i64>)>,
    /// Joined when first needed, and let go after both.
    queue: Option<ThreadQueue>,
}

/// `UISettings::new` would keep the class factory for the whole process,
/// while the library it is in may unload as the last thread like this one
/// leaves COM: the next one to start would call into nothing.
fn activate_settings() -> windows::core::Result<UISettings> {
    // SAFETY: names a system class; the thread is in COM.
    unsafe { RoActivateInstance(&HSTRING::from(UISettings::NAME)) }?.cast()
}

impl WindowsEffects {
    pub(super) fn new(window: isize, changes: Asker) -> WindowsEffects {
        WindowsEffects { window, changes, settings: None, capabilities: None, queue: None }
    }

    fn settings(&mut self) -> windows::core::Result<&UISettings> {
        if self.settings.is_none() {
            let settings = activate_settings()?;
            let changes = self.changes.clone();
            let token = settings.AdvancedEffectsEnabledChanged(&TypedEventHandler::new(move |_, _| {
                changes.ask(Ask::Read);
                Ok(())
            }));
            self.settings = Some((settings, token.ok()));
        }
        self.settings.as_ref().map(|(settings, _)| settings).ok_or_else(windows::core::Error::empty)
    }

    fn capabilities(&mut self) -> windows::core::Result<&CompositionCapabilities> {
        if self.capabilities.is_none() {
            self.open_capabilities()?;
        }
        self.capabilities.as_ref().map(|(capabilities, _)| capabilities).ok_or_else(windows::core::Error::empty)
    }

    fn open_capabilities(&mut self) -> windows::core::Result<()> {
        if self.queue.is_none() {
            self.queue = Some(ThreadQueue::join()?);
        }
        let window = HWND(self.window as *mut core::ffi::c_void);
        let factory = windows::core::factory::<CompositionCapabilities, ICompositionCapabilitiesInteropFactory>()?;
        // SAFETY: only names a window; one that is gone is refused.
        let capabilities = unsafe { factory.GetForWindow(window) }?;
        let changes = self.changes.clone();
        let token = capabilities.Changed(&TypedEventHandler::new(move |_, _| {
            changes.ask(Ask::Read);
            Ok(())
        }));
        self.capabilities = Some((capabilities, token.ok()));
        Ok(())
    }

    fn close_settings(&mut self) {
        if let Some((settings, Some(token))) = self.settings.take() {
            let _ = settings.RemoveAdvancedEffectsEnabledChanged(token);
        }
    }

    fn close_capabilities(&mut self) {
        if let Some((capabilities, Some(token))) = self.capabilities.take() {
            let _ = capabilities.RemoveChanged(token);
        }
    }
}

impl EffectsSource for WindowsEffects {
    fn read(&mut self) -> EffectsReport {
        let transparency = self.settings().and_then(UISettings::AdvancedEffectsEnabled);
        let supported = self.capabilities().and_then(CompositionCapabilities::AreEffectsSupported);
        let fast = self.capabilities().and_then(CompositionCapabilities::AreEffectsFast);
        // One that stopped answering is opened again at the next reading.
        if transparency.is_err() {
            self.close_settings();
        }
        if supported.is_err() || fast.is_err() {
            self.close_capabilities();
        }
        let code = |answer: &windows::core::Result<bool>| answer.as_ref().err().map(|error| error.code().0 as u32);
        EffectsReport {
            refused: EffectsRefused { transparency: code(&transparency), supported: code(&supported), fast: code(&fast) },
            reading: EffectsReading { transparency: transparency.ok(), supported: supported.ok(), fast: fast.ok() },
        }
    }
}

impl Drop for WindowsEffects {
    fn drop(&mut self) {
        self.close_settings();
        self.close_capabilities();
    }
}
