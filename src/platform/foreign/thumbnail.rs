//! A live preview of another process's window, composed by DWM into one of
//! Hexway's windows: `ThumbnailLink` owns the registration and unregisters it
//! when it drops. DWM draws it outside Direct2D, so it cannot be clipped,
//! faded or slid; it is registered hidden and shown only where and when the
//! caller says. Nothing here sends to the source window.

// -- Std Imports --
use std::marker::PhantomData;

// -- Windows Imports --
use windows::Win32::Foundation::RECT;
use windows::Win32::Graphics::Dwm::{
    DWM_THUMBNAIL_PROPERTIES, DWM_TNP_RECTDESTINATION, DWM_TNP_RECTSOURCE,
    DWM_TNP_SOURCECLIENTAREAONLY, DWM_TNP_VISIBLE, DwmRegisterThumbnail, DwmUnregisterThumbnail,
    DwmUpdateThumbnailProperties,
};
use windows::Win32::UI::WindowsAndMessaging::IsIconic;

// -- Crate Imports --
use super::foreign_window::ForeignWindow;
use crate::platform::monitor::ScreenRectangle;
use crate::platform::window::WindowHandle;

/// A registered preview of `source` in one of Hexway's windows. Not `Send`:
/// it belongs to the UI thread that owns its destination.
pub struct ThumbnailLink {
    thumbnail: isize,
    source: ForeignWindow,
    _not_send: PhantomData<*const ()>,
}

impl ThumbnailLink {
    /// Register a hidden preview of `source` in `destination`. `None` when the
    /// source is gone or minimized (DWM has no image of it then), or DWM
    /// refuses.
    pub fn register(destination: WindowHandle, source: ForeignWindow) -> Option<ThumbnailLink> {
        // SAFETY: a read of the source's state.
        if !source.is_alive() || unsafe { IsIconic(source.handle()) }.as_bool() {
            return None;
        }
        // SAFETY: both handles name live top-level windows; DWM keeps the
        // registration until it is unregistered or a window goes.
        let thumbnail =
            unsafe { DwmRegisterThumbnail(destination.hwnd(), source.handle()) }.ok()?;
        let link = ThumbnailLink {
            thumbnail,
            source,
            _not_send: PhantomData,
        };
        link.show(None);
        Some(link)
    }

    /// Show the preview at `destination` (client pixels of the destination),
    /// cropped to the source's visible frame; `None` hides it.
    pub fn show(&self, destination: Option<ScreenRectangle>) {
        let crop = self.source.visible_part();
        let mut flags = DWM_TNP_VISIBLE | DWM_TNP_SOURCECLIENTAREAONLY;
        let mut properties = DWM_THUMBNAIL_PROPERTIES {
            fVisible: destination.is_some().into(),
            fSourceClientAreaOnly: false.into(),
            ..Default::default()
        };
        if let Some(destination) = destination {
            flags |= DWM_TNP_RECTDESTINATION;
            properties.rcDestination = rect(destination);
        }
        if let Some(crop) = crop {
            flags |= DWM_TNP_RECTSOURCE;
            properties.rcSource = rect(crop);
        }
        properties.dwFlags = flags;
        // SAFETY: the registration is this link's own, and the properties live
        // through the call.
        unsafe {
            let _ = DwmUpdateThumbnailProperties(self.thumbnail, &properties);
        }
    }
}

impl Drop for ThumbnailLink {
    fn drop(&mut self) {
        // SAFETY: the registration is this link's own; once its destination
        // is gone DWM has released it already and the call fails harmlessly.
        unsafe {
            let _ = DwmUnregisterThumbnail(self.thumbnail);
        }
    }
}

fn rect(rectangle: ScreenRectangle) -> RECT {
    RECT {
        left: rectangle.left,
        top: rectangle.top,
        right: rectangle.right,
        bottom: rectangle.bottom,
    }
}
