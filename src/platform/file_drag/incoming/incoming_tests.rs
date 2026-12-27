//! The target's answers, its callbacks called directly with data of the test's
//! own: no window, no drag and no clipboard is involved.

// -- Std Imports --
use std::cell::RefCell;
use std::mem::ManuallyDrop;
use std::rc::Rc;
use std::time::{Duration, Instant};

// -- Windows Imports --
use windows::Win32::Foundation::{DV_E_FORMATETC, E_NOTIMPL, HWND, POINT, POINTL, S_FALSE, S_OK};
use windows::Win32::Graphics::Gdi::HBITMAP;
use windows::Win32::System::Com::{FORMATETC, IAdviseSink, IDataObject, IDataObject_Impl, IEnumFORMATETC, IEnumSTATDATA, STGMEDIUM, STGMEDIUM_0, TYMED_GDI, TYMED_HGLOBAL};
use windows::Win32::System::Ole::{CF_HDROP, DROPEFFECT, DROPEFFECT_COPY, DROPEFFECT_LINK, DROPEFFECT_MOVE, DROPEFFECT_NONE, IDropTarget};
use windows::Win32::System::SystemServices::{MK_CONTROL, MK_SHIFT, MODIFIERKEYS_FLAGS};
use windows::Win32::UI::Shell::{IDropTargetHelper, IDropTargetHelper_Impl};
use windows::core::{BOOL, HRESULT, IUnknown, Interface, Ref, implement};

// -- Crate Imports --
use super::silence::{HEARD, SILENCE, end_lost_drag};
use super::{FileDrag, FileDropTarget, OwnDrag, answer, take_dropped_files, take_file_drag};
use crate::hexboard::drop_files;
use crate::platform::OleSession;
use crate::platform::clipboard::{ClipboardBlock, PastedFiles};

const CF_UNICODETEXT: u16 = 13;
pub(super) const NO_KEYS: MODIFIERKEYS_FLAGS = MODIFIERKEYS_FLAGS(0);
const AT: POINTL = POINTL { x: 40, y: 7 };

/// A data object of one format, and the calls that reached it.
#[implement(IDataObject)]
struct OneFormat {
    format: u16,
    bytes: Option<Vec<u8>>,
    /// Handed over in a picture's medium, whatever was asked for, and let go
    /// with that.
    picture: RefCell<Option<IUnknown>>,
    calls: Rc<RefCell<Vec<&'static str>>>,
}

impl IDataObject_Impl for OneFormat_Impl {
    fn GetData(&self, format: *const FORMATETC) -> windows::core::Result<STGMEDIUM> {
        self.calls.borrow_mut().push("get");
        // SAFETY: the caller passes a live format.
        let asked = unsafe { (*format).cfFormat };
        if let Some(kept) = self.picture.take() {
            return Ok(STGMEDIUM { tymed: TYMED_GDI.0 as u32, u: STGMEDIUM_0 { hBitmap: HBITMAP::default() }, pUnkForRelease: ManuallyDrop::new(Some(kept)) });
        }
        let bytes = self.bytes.as_ref().filter(|_| asked == self.format).ok_or(DV_E_FORMATETC)?;
        let block = ClipboardBlock::holding(bytes).expect("a block").into_raw();
        Ok(STGMEDIUM { tymed: TYMED_HGLOBAL.0 as u32, u: STGMEDIUM_0 { hGlobal: block }, pUnkForRelease: ManuallyDrop::new(None) })
    }
    fn GetDataHere(&self, _: *const FORMATETC, _: *mut STGMEDIUM) -> windows::core::Result<()> {
        Err(E_NOTIMPL.into())
    }
    fn QueryGetData(&self, format: *const FORMATETC) -> HRESULT {
        // SAFETY: the caller passes a live format.
        if unsafe { (*format).cfFormat } == self.format { S_OK } else { S_FALSE }
    }
    fn GetCanonicalFormatEtc(&self, _: *const FORMATETC, _: *mut FORMATETC) -> HRESULT {
        E_NOTIMPL
    }
    fn SetData(&self, _: *const FORMATETC, _: *const STGMEDIUM, _: BOOL) -> windows::core::Result<()> {
        self.calls.borrow_mut().push("set");
        Err(E_NOTIMPL.into())
    }
    fn EnumFormatEtc(&self, _: u32) -> windows::core::Result<IEnumFORMATETC> {
        Err(E_NOTIMPL.into())
    }
    fn DAdvise(&self, _: *const FORMATETC, _: u32, _: Ref<IAdviseSink>) -> windows::core::Result<u32> {
        Err(E_NOTIMPL.into())
    }
    fn DUnadvise(&self, _: u32) -> windows::core::Result<()> {
        Err(E_NOTIMPL.into())
    }
    fn EnumDAdvise(&self) -> windows::core::Result<IEnumSTATDATA> {
        Err(E_NOTIMPL.into())
    }
}

pub(super) type Calls = Rc<RefCell<Vec<&'static str>>>;

pub(super) fn data(format: u16, bytes: Option<Vec<u8>>) -> (IDataObject, Calls) {
    let calls = Calls::default();
    (OneFormat { format, bytes, picture: RefCell::default(), calls: Rc::clone(&calls) }.into(), calls)
}

pub(super) fn list(paths: &[&str]) -> Vec<u8> {
    drop_files::build(&paths.iter().map(|path| path.encode_utf16().collect()).collect::<Vec<_>>()).expect("a list")
}

/// A target with none of the shell's pictures.
pub(super) fn target() -> IDropTarget {
    FileDropTarget { window: HWND::default(), picture: None, files: Default::default() }.into()
}

/// What `target` answers `step` of a drag of `data` that offers `offered`.
pub(super) fn answered(target: &IDropTarget, step: &str, data: &IDataObject, (offered, keys): (DROPEFFECT, MODIFIERKEYS_FLAGS)) -> DROPEFFECT {
    let mut effect = offered;
    // SAFETY: the effect is a live local the callback writes.
    unsafe {
        match step {
            "enter" => target.DragEnter(data, keys, AT, &mut effect),
            "over" => target.DragOver(keys, AT, &mut effect),
            _ => target.Drop(data, keys, AT, &mut effect),
        }
    }
    .expect(step);
    effect
}

#[test]
fn link_is_answered_where_it_is_offered_else_copy_and_never_move() {
    for offered in 0..8 {
        let offered = DROPEFFECT(offered);
        let expected = if offered.contains(DROPEFFECT_LINK) {
            DROPEFFECT_LINK
        } else if offered.contains(DROPEFFECT_COPY) {
            DROPEFFECT_COPY
        } else {
            DROPEFFECT_NONE
        };
        assert_eq!(answer(offered), expected, "{offered:?}");
        for keys in [NO_KEYS, MK_SHIFT, MK_CONTROL, MODIFIERKEYS_FLAGS(MK_SHIFT.0 | MK_CONTROL.0)] {
            let (files, calls) = data(CF_HDROP.0, Some(list(&["C:\\a.txt"])));
            let target = target();
            for step in ["enter", "over", "drop"] {
                assert_eq!(answered(&target, step, &files, (offered, keys)), expected, "{step} {offered:?} {keys:?}");
            }
            assert!(!calls.borrow().contains(&"set"), "the source is told nothing more");
        }
    }
    take_file_drag();
    take_dropped_files();
}

#[test]
fn a_drag_of_files_is_noted_as_it_crosses_and_their_list_is_kept_when_dropped() {
    let every = DROPEFFECT(DROPEFFECT_COPY.0 | DROPEFFECT_LINK.0 | DROPEFFECT_MOVE.0);
    let bytes = list(&["C:\\Photos", "\\\\server\\share\\plan.pdf"]);
    let (files, calls) = data(CF_HDROP.0, Some(bytes.clone()));
    let target = target();
    answered(&target, "enter", &files, (every, NO_KEYS));
    assert_eq!((take_file_drag(), take_file_drag()), (Some(FileDrag::Over), None), "each is taken once");
    answered(&target, "over", &files, (every, NO_KEYS));
    assert_eq!(take_file_drag(), Some(FileDrag::Over));
    assert!(calls.borrow().is_empty(), "the list is read on a drop alone");
    // SAFETY: a call without arguments.
    unsafe { target.DragLeave() }.expect("leave");
    assert_eq!((take_file_drag(), take_dropped_files()), (Some(FileDrag::Left), None));
    answered(&target, "enter", &files, (every, NO_KEYS));
    answered(&target, "drop", &files, (every, NO_KEYS));
    assert_eq!((take_file_drag(), take_dropped_files()), (None, Some(PastedFiles::List(bytes))));
    assert_eq!((calls.borrow().as_slice(), take_dropped_files()), (["get"].as_slice(), None));
}

#[test]
fn text_and_a_drag_of_nothing_are_refused_and_not_noted() {
    let (text, _) = data(CF_UNICODETEXT, Some(vec![104, 0, 0, 0]));
    let target = target();
    for step in ["enter", "over", "drop"] {
        assert_eq!(answered(&target, step, &text, (DROPEFFECT_LINK, NO_KEYS)), DROPEFFECT_NONE, "{step}");
    }
    let mut effect = DROPEFFECT_LINK;
    // SAFETY: the effect is a live local; no data object is passed.
    unsafe { target.DragEnter(None, NO_KEYS, AT, &mut effect) }.expect("enter");
    assert_eq!((effect, take_file_drag(), take_dropped_files()), (DROPEFFECT_NONE, None, None));
}

#[test]
fn a_drop_with_no_file_in_it_or_that_cannot_be_read_has_no_effect_and_is_said() {
    for (bytes, said) in [(Some(list(&[])), PastedFiles::List(list(&[]))), (Some(vec![1, 2, 3]), PastedFiles::List(vec![1, 2, 3])), (None, PastedFiles::Unread)] {
        let (files, _) = data(CF_HDROP.0, bytes);
        let target = target();
        answered(&target, "enter", &files, (DROPEFFECT_LINK, NO_KEYS));
        assert_eq!(answered(&target, "drop", &files, (DROPEFFECT_LINK, NO_KEYS)), DROPEFFECT_NONE, "{said:?}");
        let dropped = take_dropped_files();
        match (&said, &dropped) {
            // A block may be longer than what was put in it.
            (PastedFiles::List(bytes), Some(PastedFiles::List(read))) => assert!(read.starts_with(bytes)),
            _ => assert_eq!(dropped, Some(said)),
        }
    }
    take_file_drag();
}

#[test]
fn a_medium_that_was_not_asked_for_is_not_read_and_is_let_go_all_the_same() {
    let (kept, held) = data(0, None);
    let picture = RefCell::new(Some(kept.cast().expect("an object")));
    drop(kept);
    let files: IDataObject = OneFormat { format: CF_HDROP.0, bytes: None, picture, calls: Calls::default() }.into();
    assert_eq!(Rc::strong_count(&held), 2);
    let target = target();
    answered(&target, "enter", &files, (DROPEFFECT_LINK, NO_KEYS));
    assert_eq!(answered(&target, "drop", &files, (DROPEFFECT_LINK, NO_KEYS)), DROPEFFECT_NONE);
    assert_eq!((take_dropped_files(), Rc::strong_count(&held)), (Some(PastedFiles::Unread), 1));
}

#[test]
fn a_file_of_the_shelf_dragged_back_over_it_changes_nothing() {
    let (files, calls) = data(CF_HDROP.0, Some(list(&["C:\\a.txt"])));
    let target = target();
    {
        let _own = OwnDrag::begin();
        for step in ["enter", "over", "drop"] {
            assert_eq!(answered(&target, step, &files, (DROPEFFECT_LINK, NO_KEYS)), DROPEFFECT_NONE, "{step}");
        }
        assert_eq!((take_file_drag(), take_dropped_files(), calls.borrow().len()), (None, None, 0));
    }
    assert_eq!(answered(&target, "enter", &files, (DROPEFFECT_LINK, NO_KEYS)), DROPEFFECT_LINK, "once it ended");
    take_file_drag();
}

/// Stands for the shell's helper, and keeps the data it was given as that may.
#[implement(IDropTargetHelper)]
struct Picture {
    calls: Calls,
    data: RefCell<Option<IDataObject>>,
}

impl IDropTargetHelper_Impl for Picture_Impl {
    fn DragEnter(&self, _: HWND, data: Ref<IDataObject>, _: *const POINT, _: DROPEFFECT) -> windows::core::Result<()> {
        self.calls.borrow_mut().push("enter");
        *self.data.borrow_mut() = data.cloned();
        Ok(())
    }
    fn DragLeave(&self) -> windows::core::Result<()> {
        self.calls.borrow_mut().push("leave");
        self.data.take();
        Ok(())
    }
    fn DragOver(&self, _: *const POINT, _: DROPEFFECT) -> windows::core::Result<()> {
        self.calls.borrow_mut().push("over");
        Ok(())
    }
    fn Drop(&self, _: Ref<IDataObject>, _: *const POINT, _: DROPEFFECT) -> windows::core::Result<()> {
        self.calls.borrow_mut().push("drop");
        self.data.take();
        Ok(())
    }
    fn Show(&self, _: BOOL) -> windows::core::Result<()> {
        Ok(())
    }
}

#[test]
fn a_drag_whose_program_died_ends_as_one_that_left_and_lets_its_data_go() {
    // A drag the window refuses shows its picture there all the same.
    for format in [CF_HDROP.0, CF_UNICODETEXT] {
        let shown = Calls::default();
        let picture: IDropTargetHelper = Picture { calls: Rc::clone(&shown), data: RefCell::default() }.into();
        let target: IDropTarget = FileDropTarget { window: HWND::default(), picture: Some(picture), files: Default::default() }.into();
        let (files, held) = data(format, Some(list(&["C:\\a.txt"])));
        answered(&target, "enter", &files, (DROPEFFECT_LINK, NO_KEYS));
        answered(&target, "over", &files, (DROPEFFECT_LINK, NO_KEYS));
        take_file_drag();
        drop(files);
        assert_eq!(Rc::strong_count(&held), 2, "the picture's");
        let late = Instant::now() + SILENCE;
        end_lost_drag(true, late);
        end_lost_drag(false, late - SILENCE / 2);
        assert_eq!((take_file_drag(), shown.borrow().len()), (None, 2), "a button held, or a short silence");
        end_lost_drag(false, late);
        assert_eq!((take_file_drag(), shown.borrow().as_slice()), (Some(FileDrag::Left), ["enter", "over", "leave"].as_slice()));
        assert_eq!((Rc::strong_count(&held), HEARD.with_borrow(Option::is_none)), (1, true), "nor does a timer stay");
        end_lost_drag(false, late + Duration::from_secs(9));
        assert_eq!((take_file_drag(), shown.borrow().len()), (None, 3), "once");
    }
}

#[test]
fn a_slow_program_still_drops_after_its_drag_was_taken_for_lost() {
    let bytes = list(&["C:\\a.txt"]);
    let (files, _) = data(CF_HDROP.0, Some(bytes.clone()));
    let target = target();
    for steps in [&["drop"][..], &["over", "drop"]] {
        answered(&target, "enter", &files, (DROPEFFECT_LINK, NO_KEYS));
        end_lost_drag(false, Instant::now() + SILENCE);
        assert_eq!(take_file_drag(), Some(FileDrag::Left));
        for step in steps {
            assert_eq!(answered(&target, step, &files, (DROPEFFECT_LINK, NO_KEYS)), DROPEFFECT_LINK);
        }
        assert_eq!((take_dropped_files(), HEARD.with_borrow(Option::is_none)), (Some(PastedFiles::List(bytes.clone())), true));
    }
}

#[test]
fn the_shell_s_helper_for_the_drag_s_picture_is_there() {
    let _ole = OleSession::enter();
    assert!(FileDropTarget::over(HWND::default()).picture.is_some());
}
