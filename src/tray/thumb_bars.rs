//! The thumbnail toolbars apps add under their windows' previews, owned by
//! the tray thread, memory only. A window is named by its handle bits and
//! its process's stamp, so a new process behind the same bits starts over.
//! An add sets a window's buttons whole; an update changes, button by
//! button, only the parts its mask gives; an image list may come before or
//! after the buttons that use it. Each change takes the next number of one
//! counter, so a picture of an older set is never shown for a newer one.
//! Dead windows go first; then a new window past `MOST_THUMB_BARS` is
//! refused.

// -- Std Imports --
use std::sync::Arc;

// -- Crate Imports --
use super::admission::Refusal;
use super::identity::ProcessStamp;
use super::thumb_bar::{ButtonCall, GIVES_FLAGS, GIVES_ICON, GIVES_IMAGE, GIVES_TIP, ImageStrip};
use crate::ui::copy::ShownText;

/// The most windows with a toolbar held.
pub(crate) const MOST_THUMB_BARS: usize = 64;
/// A button's flags: disabled, closing the preview on a click, drawn with no
/// plate, hidden, and only shown.
pub(crate) const BUTTON_DISABLED: u32 = 0x1;
pub(crate) const BUTTON_DISMISSES: u32 = 0x2;
pub(crate) const BUTTON_NO_PLATE: u32 = 0x4;
pub(crate) const BUTTON_HIDDEN: u32 = 0x8;
pub(crate) const BUTTON_SHOWS_ONLY: u32 = 0x10;

/// One button as a toolbar holds it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct ThumbButton<P> {
    pub(crate) id: u32,
    /// Its image in the window's image list, when it shows one.
    pub(crate) image: Option<u32>,
    /// The tray's own copy of its icon, which wins over the image.
    pub(crate) icon: Option<P>,
    pub(crate) tip: Option<ShownText>,
    pub(crate) flags: u32,
}

/// One window's toolbar.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct ThumbBar<P> {
    pub(crate) window: isize,
    pub(crate) process: ProcessStamp,
    pub(crate) buttons: Vec<ThumbButton<P>>,
    pub(crate) strip: Option<Arc<ImageStrip>>,
    /// The change it last took.
    pub(crate) sequence: u64,
}

/// Every window's toolbar, in the order they first came.
pub(crate) struct ThumbBars<P> {
    bars: Vec<ThumbBar<P>>,
    sequence: u64,
    changed: bool,
}

impl<P> Default for ThumbBars<P> {
    fn default() -> ThumbBars<P> {
        ThumbBars { bars: Vec::new(), sequence: 0, changed: false }
    }
}

impl<P: Clone> ThumbBars<P> {
    pub(crate) fn bars(&self) -> &[ThumbBar<P>] {
        &self.bars
    }

    /// Whether anything changed since the last take, leaving no.
    pub(crate) fn take_changed(&mut self) -> bool {
        std::mem::take(&mut self.changed)
    }

    /// The windows holding a toolbar.
    pub(crate) fn windows(&self) -> Vec<isize> {
        self.bars.iter().map(|bar| bar.window).collect()
    }

    /// Forget every toolbar: the role was given back.
    pub(crate) fn clear(&mut self) {
        self.changed |= !self.bars.is_empty();
        self.bars.clear();
    }

    /// Remove every toolbar whose window is gone or of another process now.
    pub(crate) fn prune(&mut self, owner_of: &dyn Fn(isize) -> Option<ProcessStamp>) {
        let before = self.bars.len();
        self.bars.retain(|bar| owner_of(bar.window) == Some(bar.process));
        self.changed |= self.bars.len() != before;
    }

    /// `window`'s buttons are `calls`, whole; `copy_icon` makes the tray's own
    /// copy of an icon handle.
    pub(crate) fn add(
        &mut self,
        window: isize,
        calls: &[ButtonCall],
        owner_of: &dyn Fn(isize) -> Option<ProcessStamp>,
        copy_icon: &mut dyn FnMut(u32) -> Option<P>,
    ) -> Result<(), Refusal> {
        let index = self.bar_of(window, owner_of, true)?;
        let mut buttons = Vec::with_capacity(calls.len());
        for call in calls {
            let mut button = ThumbButton { id: call.id, image: None, icon: None, tip: None, flags: 0 };
            apply(&mut button, call, copy_icon);
            buttons.push(button);
        }
        self.bars[index].buttons = buttons;
        self.touch(index);
        Ok(())
    }

    /// `window`'s buttons named in `calls` take the parts their masks give;
    /// a window with no toolbar, or a button it does not hold, is refused.
    pub(crate) fn update(
        &mut self,
        window: isize,
        calls: &[ButtonCall],
        owner_of: &dyn Fn(isize) -> Option<ProcessStamp>,
        copy_icon: &mut dyn FnMut(u32) -> Option<P>,
    ) -> Result<(), Refusal> {
        let index = self.bar_of(window, owner_of, false)?;
        let buttons = &mut self.bars[index].buttons;
        if calls.iter().any(|call| !buttons.iter().any(|button| button.id == call.id)) {
            return Err(Refusal::Unknown);
        }
        for call in calls {
            if let Some(button) = buttons.iter_mut().find(|button| button.id == call.id) {
                apply(button, call, copy_icon);
            }
        }
        self.touch(index);
        Ok(())
    }

    /// `window`'s image list is `strip`.
    pub(crate) fn set_images(
        &mut self,
        window: isize,
        strip: ImageStrip,
        owner_of: &dyn Fn(isize) -> Option<ProcessStamp>,
    ) -> Result<(), Refusal> {
        let index = self.bar_of(window, owner_of, true)?;
        self.bars[index].strip = Some(Arc::new(strip));
        self.touch(index);
        Ok(())
    }

    /// The index of `window`'s toolbar, made when `make` and room allows.
    fn bar_of(&mut self, window: isize, owner_of: &dyn Fn(isize) -> Option<ProcessStamp>, make: bool) -> Result<usize, Refusal> {
        let stamp = owner_of(window).ok_or(Refusal::BadgeWindow)?;
        if let Some(held) = self.bars.iter().position(|bar| bar.window == window) {
            if self.bars[held].process == stamp {
                return Ok(held);
            }
            self.bars.remove(held);
            self.changed = true;
        }
        if !make {
            return Err(Refusal::Unknown);
        }
        self.prune(owner_of);
        if self.bars.len() >= MOST_THUMB_BARS {
            return Err(Refusal::Flood);
        }
        self.bars.push(ThumbBar { window, process: stamp, buttons: Vec::new(), strip: None, sequence: 0 });
        Ok(self.bars.len() - 1)
    }

    fn touch(&mut self, index: usize) {
        self.sequence += 1;
        self.bars[index].sequence = self.sequence;
        self.changed = true;
    }
}

/// Set the parts of `button` that `call`'s mask gives.
fn apply<P>(button: &mut ThumbButton<P>, call: &ButtonCall, copy_icon: &mut dyn FnMut(u32) -> Option<P>) {
    if call.mask & GIVES_IMAGE != 0 {
        button.image = Some(call.image);
    }
    if call.mask & GIVES_ICON != 0 {
        button.icon = if call.icon == 0 { None } else { copy_icon(call.icon) };
    }
    if call.mask & GIVES_TIP != 0 {
        button.tip = call.tip.clone().filter(|tip| !tip.is_empty());
    }
    if call.mask & GIVES_FLAGS != 0 {
        button.flags = call.flags;
    }
}
