//! The shelf's notch as the application holds it: the record, and one window
//! while the setting is on and the main screen has a top bar. The window
//! stands right under the bar's own in the order, as wide, and draws the
//! ground of both: a bar over it draws only what stands on that ground
//! (`LentGround`), so bar and notch are one shape on one piece of glass. The
//! bar's window is cut away over the notch, where the pointer then reaches
//! this one. It takes the activation only while its card is open (`card`), and
//! no work area counts it.

// Submodules.
mod bring;
mod card;
#[cfg(test)]
mod card_tests;
mod content;
mod copying;
#[cfg(test)]
mod copying_tests;
mod dragging;
#[cfg(test)]
mod drag_tests;
mod frame;
mod opening;
mod pointer;
mod receiving;
mod saving;
mod stand;
#[cfg(test)]
mod stand_tests;
mod thumbnails;

// -- Std Imports --
use std::cell::RefCell;
use std::path::PathBuf;
use std::rc::Rc;

// -- Crate Imports --
use super::glass::GlassStand;
use crate::config::TakenOff;
use crate::error::Error;
use crate::platform::{
    DropTargetRegistration, ForeignWindow, PastedFiles, PhysicalSize, ScreenRectangle, SeenFile, Window, WindowHandle, create_notch_window,
    register_file_drop_target,
};
use crate::render::{LogicalRect, LogicalSize, RenderDevice, Stop, SurfaceOpacity, WindowSurface};
use crate::ui::ShelfNotch;
use content::Notice;
use copying::Copying;
use dragging::DraggedFile;
use opening::Endings;
use saving::Kept;

/// The ground of a bar whose notch draws it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum LentGround {
    Solid,
    Glass,
}

/// Where the file dialog leaves what was picked: nothing when it was
/// cancelled, or why it could not be asked.
type PickedFiles = Rc<RefCell<Option<Result<Option<Vec<PathBuf>>, String>>>>;

/// What is on the shelf, and the notch while there is one.
#[derive(Default)]
pub(super) struct ShelfSide {
    /// Read when the notch first shows.
    kept: Option<Kept>,
    /// What a look at each file found, the last time.
    seen: Vec<(PathBuf, SeenFile)>,
    copying: Copying,
    endings: Endings,
    pub(super) notch: Option<NotchInstance>,
    /// The notch's window could not be made, and that was said.
    refused: bool,
    /// A press went down on the closed notch: what had the front before it.
    press: Option<Option<ForeignWindow>>,
    /// What gets the front back when the card closes.
    return_to: Option<ForeignWindow>,
    /// The keyboard's step opened the card: the front goes back to that
    /// window alone.
    by_step: bool,
    notice: Option<Notice>,
    /// What an undo puts back.
    taken_off: Option<TakenOff>,
    /// The card's file dialog is up, or what it picked is still to be taken.
    asking: bool,
    picked: PickedFiles,
    pasted: Rc<RefCell<Option<PastedFiles>>>,
    /// The card shows what was dropped, and has not taken the front.
    unfocused: bool,
    dragged: DraggedFile,
    thumbnails: thumbnails::Thumbnails,
}

/// The notch's window and what it draws. Field order is drop order: the
/// surface releases before its window is destroyed.
pub(super) struct NotchInstance {
    pub(super) handle: WindowHandle,
    /// It takes files dragged onto it (`receiving`).
    _drop_target: Option<DropTargetRegistration>,
    pub(super) surface: WindowSurface,
    pub(super) glass: GlassStand,
    pub(super) notch: ShelfNotch,
    /// The bar it hangs from.
    bar: WindowHandle,
    placed: ScreenRectangle,
    dpi: u32,
    /// What it draws, as last drawn, and what its window is cut to for that,
    /// as last set: another size or scale cuts the same shape elsewhere.
    reach: Vec<LogicalRect>,
    cut: Vec<ScreenRectangle>,
    /// The bar's tint along its glass, as last drawn.
    tint: Vec<Stop>,
    shown: bool,
    window: Window,
}

impl NotchInstance {
    fn new(render_device: &RenderDevice, bar: WindowHandle, (placed, dpi): (ScreenRectangle, u32), console: bool) -> Result<NotchInstance, Error> {
        let window = create_notch_window(placed)?;
        let handle = window.handle();
        let size = PhysicalSize { width: placed.width() as u32, height: placed.height() as u32 };
        let surface = render_device.create_window_surface(handle, size, dpi, SurfaceOpacity::Translucent)?;
        Ok(NotchInstance {
            handle,
            _drop_target: register_file_drop_target(handle),
            surface,
            // The bar shows where it comes, on glass of its own or not.
            glass: GlassStand::over_something_shown(),
            notch: ShelfNotch::new(console, LogicalSize { width: 0.0, height: 0.0 }),
            bar,
            placed,
            dpi,
            reach: Vec::new(),
            cut: Vec::new(),
            tint: Vec::new(),
            shown: false,
            window,
        })
    }
}

