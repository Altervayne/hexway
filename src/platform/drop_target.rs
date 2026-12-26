//! Each bar as an OLE drop target that accepts nothing: a file dragged from
//! another app over a window button rests there, and the window comes
//! forward so the drop can land in it, as Windows' own taskbar does. Every
//! answer is "no effect", so dropping on the bar itself does nothing. The
//! target is a small COM object of our own implementing `IDropTarget`; its
//! callbacks run on the UI thread from OLE's own messages, only note where
//! the drag is and wake the handler, and never send to a window or wait. A
//! registration is revoked when its guard drops, while the bar's window
//! still exists, and before OLE leaves the thread.

// -- Std Imports --
use std::cell::Cell;

// -- Windows Imports --
use windows::Win32::Foundation::{HWND, POINTL};
use windows::Win32::System::Com::IDataObject;
use windows::Win32::System::Ole::{
    DROPEFFECT, DROPEFFECT_NONE, IDropTarget, IDropTarget_Impl, RegisterDragDrop, RevokeDragDrop,
};
use windows::Win32::System::SystemServices::MODIFIERKEYS_FLAGS;
use windows::core::{Ref, implement};

// -- Crate Imports --
use super::input::PhysicalPoint;
use super::message_loop::with_current_handler;
use super::system_event::{SystemEvent, note_system_event};
use super::window::WindowHandle;

// #########
// # Hover #
// #########

/// Where a drag from another app is, as the bars last heard.
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum DragHover {
    /// Over the bar `bar` at `point`, in physical screen pixels.
    Over {
        bar: WindowHandle,
        point: PhysicalPoint,
    },
    /// It left the bar, or was dropped on it.
    Ended,
}

thread_local! {
    static HOVER: Cell<Option<DragHover>> = const { Cell::new(None) };
}

/// What the drag did since the last call, if anything.
pub fn take_drag_hover() -> Option<DragHover> {
    HOVER.with(Cell::take)
}

/// Note what the drag did and wake the handler, now when no handler is on
/// the stack, else at the next one.
fn note_hover(hover: DragHover) {
    HOVER.with(|cell| cell.set(Some(hover)));
    note_system_event(SystemEvent::DragHovered);
    with_current_handler(|_| {});
}

// ##########
// # Target #
// ##########

/// The COM object one bar registers.
#[implement(IDropTarget)]
struct DropTarget {
    bar: WindowHandle,
}

impl DropTarget {
    /// Note the drag over the bar at `point`.
    fn note_over(&self, point: &POINTL) {
        note_hover(DragHover::Over {
            bar: self.bar,
            point: PhysicalPoint {
                x: point.x,
                y: point.y,
            },
        });
    }
}

/// Answer "no effect" through `effect`.
///
/// # Safety
/// `effect` is null or writable, as OLE passes it.
unsafe fn refuse(effect: *mut DROPEFFECT) {
    if !effect.is_null() {
        // SAFETY: the caller's contract; it is not null.
        unsafe { *effect = DROPEFFECT_NONE };
    }
}

impl IDropTarget_Impl for DropTarget_Impl {
    fn DragEnter(
        &self,
        _data: Ref<IDataObject>,
        _keys: MODIFIERKEYS_FLAGS,
        point: &POINTL,
        effect: *mut DROPEFFECT,
    ) -> windows::core::Result<()> {
        // SAFETY: OLE passes the effect it reads back.
        unsafe { refuse(effect) };
        self.note_over(point);
        Ok(())
    }

    fn DragOver(
        &self,
        _keys: MODIFIERKEYS_FLAGS,
        point: &POINTL,
        effect: *mut DROPEFFECT,
    ) -> windows::core::Result<()> {
        // SAFETY: as `DragEnter`.
        unsafe { refuse(effect) };
        self.note_over(point);
        Ok(())
    }

    fn DragLeave(&self) -> windows::core::Result<()> {
        note_hover(DragHover::Ended);
        Ok(())
    }

    fn Drop(
        &self,
        _data: Ref<IDataObject>,
        _keys: MODIFIERKEYS_FLAGS,
        _point: &POINTL,
        effect: *mut DROPEFFECT,
    ) -> windows::core::Result<()> {
        // SAFETY: as `DragEnter`.
        unsafe { refuse(effect) };
        note_hover(DragHover::Ended);
        Ok(())
    }
}

// ################
// # Registration #
// ################

/// A window registered as a drop target, revoked on drop.
pub struct DropTargetRegistration {
    window: HWND,
    /// Our own reference to the object; OLE holds another while registered.
    _target: IDropTarget,
}

impl DropTargetRegistration {
    /// Register `bar` as a drop target. `None` when OLE refuses it: the bar
    /// works as before, without the drag rest.
    pub fn register(bar: WindowHandle) -> Option<DropTargetRegistration> {
        match DropTargetRegistration::of(bar, DropTarget { bar }.into()) {
            Ok(registration) => Some(registration),
            Err(error) => {
                eprintln!(
                    "hexway: a bar could not take drags (hresult 0x{:08X}); dragging a file over \
                     a window button will not bring it forward",
                    error.code().0 as u32
                );
                None
            }
        }
    }

    /// Register `target` for `window`, a live window of this thread.
    pub(super) fn of(window: WindowHandle, target: IDropTarget) -> windows::core::Result<DropTargetRegistration> {
        // SAFETY: a live window of this thread, which OLE serves.
        unsafe { RegisterDragDrop(window.hwnd(), &target) }?;
        Ok(DropTargetRegistration { window: window.hwnd(), _target: target })
    }
}

impl Drop for DropTargetRegistration {
    fn drop(&mut self) {
        // SAFETY: revokes the registration `register` made on the same window,
        // which still exists; OLE releases its reference here.
        unsafe {
            let _ = RevokeDragDrop(self.window);
        }
    }
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::{DragHover, DropTarget, DropTargetRegistration, take_drag_hover};
    use crate::platform::OleSession;
    use crate::platform::input::PhysicalPoint;
    use crate::platform::window::WindowHandle;
    use windows::Win32::Foundation::POINTL;
    use windows::Win32::System::Ole::{DROPEFFECT, DROPEFFECT_COPY, DROPEFFECT_NONE, IDropTarget};
    use windows::Win32::System::SystemServices::MODIFIERKEYS_FLAGS;
    use windows::Win32::UI::WindowsAndMessaging::{
        CreateWindowExW, DestroyWindow, WINDOW_EX_STYLE, WS_POPUP,
    };
    use windows::core::w;

    /// A never-shown window of this thread, destroyed on drop.
    struct HiddenWindow(WindowHandle);

    impl HiddenWindow {
        fn new() -> HiddenWindow {
            // SAFETY: a popup of the system's static class, never shown,
            // owned by this thread and destroyed in `drop`.
            let window = unsafe {
                CreateWindowExW(
                    WINDOW_EX_STYLE(0),
                    w!("STATIC"),
                    None,
                    WS_POPUP,
                    0,
                    0,
                    1,
                    1,
                    None,
                    None,
                    None,
                    None,
                )
            }
            .expect("a hidden window");
            HiddenWindow(WindowHandle::from_raw(window))
        }
    }

    impl Drop for HiddenWindow {
        fn drop(&mut self) {
            // SAFETY: destroys the window `new` made on this thread.
            let _ = unsafe { DestroyWindow(self.0.hwnd()) };
        }
    }

    #[test]
    fn a_dropped_registration_revokes_so_the_bar_registers_again() {
        let _ole = OleSession::enter();
        let window = HiddenWindow::new();
        let first = DropTargetRegistration::register(window.0);
        assert!(first.is_some(), "a live window of this thread registers");
        assert!(
            DropTargetRegistration::register(window.0).is_none(),
            "a window takes one target at a time"
        );
        drop(first);
        assert!(
            DropTargetRegistration::register(window.0).is_some(),
            "the dropped guard revoked its registration"
        );
    }

    #[test]
    fn every_answer_is_no_effect_and_only_notes_the_drag() {
        let window = HiddenWindow::new();
        let target: IDropTarget = DropTarget { bar: window.0 }.into();
        let keys = MODIFIERKEYS_FLAGS(0);
        let point = POINTL { x: 40, y: 7 };
        let mut effect: DROPEFFECT = DROPEFFECT_COPY;
        // SAFETY: the effect is a live local the callback writes.
        unsafe { target.DragOver(keys, point, &mut effect) }.expect("drag over");
        assert_eq!(effect, DROPEFFECT_NONE);
        let over = DragHover::Over {
            bar: window.0,
            point: PhysicalPoint { x: 40, y: 7 },
        };
        assert!(take_drag_hover() == Some(over));
        effect = DROPEFFECT_COPY;
        // SAFETY: as above; no data object is passed.
        unsafe { target.Drop(None, keys, point, &mut effect) }.expect("drop");
        assert_eq!(effect, DROPEFFECT_NONE, "a drop on the bar takes nothing");
        assert!(take_drag_hover() == Some(DragHover::Ended));
        // SAFETY: takes no arguments.
        unsafe { target.DragLeave() }.expect("drag leave");
        assert!(take_drag_hover() == Some(DragHover::Ended));
        assert!(take_drag_hover().is_none(), "each note is taken once");
    }
}
