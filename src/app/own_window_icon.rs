//! The icon one of Hexway's own windows shows in Alt+Tab and on Explorer's
//! taskbar: the program's icon resource at the window's scale (Hexsnap's for
//! the Hexsnap editor), or, from a program built without one, the logo drawn
//! by the render device. It is made again when the scale changes. The icon
//! shown before stays alive until the next change; the owner keeps this
//! after its window, since an icon outlives the window showing it.

// -- Crate Imports --
use crate::platform::{OwnIcon, OwnIconKind, WindowHandle, icon_sides};
use crate::render::RenderDevice;
use crate::ui::paint_own_icon;

/// The window's own icon, and the scale it was made for.
struct IconMade {
    _icon: OwnIcon,
    dpi: u32,
}

/// A window's own icon, followed as its scale changes: the program's by
/// default.
#[derive(Default)]
pub(crate) struct OwnWindowIcon {
    kind: OwnIconKind,
    icon: Option<IconMade>,
    retired: Option<IconMade>,
}

impl OwnWindowIcon {
    /// A window's icon that is `kind`, before its first `follow`.
    pub(crate) fn of(kind: OwnIconKind) -> OwnWindowIcon {
        OwnWindowIcon { kind, ..OwnWindowIcon::default() }
    }

    /// Give `window` its icon for `dpi`, made again when its scale changed
    /// since. Without one it keeps the generic icon.
    pub(crate) fn follow(&mut self, window: WindowHandle, dpi: u32, render_device: &RenderDevice) {
        if self.icon.as_ref().is_some_and(|made| made.dpi == dpi) {
            return;
        }
        let made = OwnIcon::from_resource(self.kind, dpi)
            .or_else(|| drawn_icon(dpi, render_device))
            .map(|icon| IconMade { _icon: icon, dpi });
        if let Some(made) = &made {
            made._icon.set_on(window);
        }
        swap_in(&mut self.icon, &mut self.retired, made);
    }
}

/// The logo drawn as an icon, for a program that carries none.
fn drawn_icon(dpi: u32, render_device: &RenderDevice) -> Option<OwnIcon> {
    let (small, big) = icon_sides(dpi);
    let draw = |side| render_device.draw_pixels(side, dpi, paint_own_icon).ok();
    draw(small).zip(draw(big)).and_then(|(small, big)| OwnIcon::new(&small, &big))
}

/// Show `new` in place of `current`, which is kept as `retired` until the next
/// change; a failed one (`None`) keeps the icon shown now.
fn swap_in<Icon>(current: &mut Option<Icon>, retired: &mut Option<Icon>, new: Option<Icon>) {
    if let Some(new) = new {
        *retired = current.replace(new);
    }
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::swap_in;

    #[test]
    fn a_new_icon_retires_the_one_shown_and_a_failed_one_keeps_both() {
        let (mut current, mut retired) = (Some(1), Some(0));
        swap_in(&mut current, &mut retired, Some(2));
        assert_eq!((current, retired), (Some(2), Some(1)));
        swap_in(&mut current, &mut retired, None);
        assert_eq!((current, retired), (Some(2), Some(1)), "a failed one keeps both");
    }
}
