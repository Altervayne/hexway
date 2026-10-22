//! A live preview of another process's window, composed by DWM into one of
//! Hexway's windows: `ThumbnailLink` owns the registration and unregisters it
//! when it drops. DWM draws it outside Direct2D, so it cannot be clipped,
//! faded or slid; it is registered hidden and shown only where and when the
//! caller says. A minimized window shows DWM's image of it from when it
//! minimized, whole, since its visible frame is then its caption. Nothing
//! here sends to the source window.

// -- Std Imports --
use std::marker::PhantomData;

// -- Windows Imports --
use windows::Win32::Foundation::RECT;
use windows::Win32::Graphics::Dwm::{
    DWM_THUMBNAIL_PROPERTIES, DWM_TNP_RECTDESTINATION, DWM_TNP_RECTSOURCE,
    DWM_TNP_SOURCECLIENTAREAONLY, DWM_TNP_VISIBLE, DwmQueryThumbnailSourceSize,
    DwmRegisterThumbnail, DwmUnregisterThumbnail, DwmUpdateThumbnailProperties,
};

// -- Crate Imports --
use super::foreign_window::ForeignWindow;
use super::preview_source::holds_image;
use crate::platform::monitor::ScreenRectangle;
use crate::platform::window::WindowHandle;

/// A registered preview of `source` in one of Hexway's windows. Not `Send`:
/// it belongs to the UI thread that owns its destination.
pub struct ThumbnailLink {
    thumbnail: isize,
    source: ForeignWindow,
    /// The size of DWM's image of a source minimized when it registered, in
    /// physical pixels.
    image: Option<(i32, i32)>,
    _not_send: PhantomData<*const ()>,
}

impl ThumbnailLink {
    /// Register a hidden preview of `source` in `destination`. `None` when the
    /// source is gone or asks not to be captured, when it is minimized and
    /// `minimized` previews are off or DWM keeps no image of it, or when DWM
    /// refuses.
    pub fn register(
        destination: WindowHandle,
        source: ForeignWindow,
        minimized: bool,
    ) -> Option<ThumbnailLink> {
        if !source.is_alive() || !source.allows_capture() {
            return None;
        }
        let iconic = source.is_minimized();
        if iconic && !minimized {
            return None;
        }
        // SAFETY: both handles name live top-level windows; DWM keeps the
        // registration until it is unregistered or a window goes.
        let thumbnail =
            unsafe { DwmRegisterThumbnail(destination.hwnd(), source.handle()) }.ok()?;
        let mut link = ThumbnailLink {
            thumbnail,
            source,
            image: None,
            _not_send: PhantomData,
        };
        if iconic {
            link.image = Some(link.minimized_image()?);
        }
        link.show(None);
        Some(link)
    }

    /// The size of DWM's source for a minimized window, when it is an image
    /// of the window rather than its caption: a window that started minimized
    /// has none.
    fn minimized_image(&self) -> Option<(i32, i32)> {
        // SAFETY: the registration is this link's own.
        let size = unsafe { DwmQueryThumbnailSourceSize(self.thumbnail) }.ok()?;
        let source = (size.cx, size.cy);
        holds_image(source, self.source.caption_size(), self.source.dpi()).then_some(source)
    }

    /// The size of DWM's image of the source, in physical pixels, when it was
    /// minimized as it registered.
    pub fn image_size(&self) -> Option<(i32, i32)> {
        self.image
    }

    /// Show the preview at `destination` (client pixels of the destination),
    /// cropped to the source's visible frame, or whole while the source is
    /// minimized; `None` hides it.
    pub fn show(&self, destination: Option<ScreenRectangle>) {
        let crop = if self.source.is_minimized() {
            None
        } else {
            self.source.visible_part()
        };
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
