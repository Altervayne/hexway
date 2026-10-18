//! The icon one of Hexway's own windows shows in Alt+Tab and on Explorer's
//! taskbar: the program's icon resource at the window's scale, or, from a
//! program built without one, the logo drawn by the render device. It is
//! made again when the scale changes, or the colours for a drawn one. The
//! icon shown before stays alive until the next change, so it is never
//! destroyed while the posted change to the new one waits; the owner keeps
//! this after its window, since an icon outlives the window showing it.

// -- Crate Imports --
use crate::platform::{OwnIcon, WindowHandle, icon_sides};
use crate::render::RenderDevice;
use crate::render::theme::Palette;
use crate::ui::paint_own_icon;

/// The window's own icon, and the scale and colours it was made for.
struct IconMade {
    _icon: OwnIcon,
    dpi: u32,
    /// `None` for the program's own icon, which no colour changes.
    palette: Option<Palette>,
}

/// A window's own icon, followed as its scale and colours change.
#[derive(Default)]
pub(crate) struct OwnWindowIcon {
    icon: Option<IconMade>,
    retired: Option<IconMade>,
}

impl OwnWindowIcon {
    /// Give `window` its icon for `dpi`, made again when its scale or a drawn
    /// icon's colours changed since. Without one it keeps the generic icon.
    pub(crate) fn follow(&mut self, window: WindowHandle, dpi: u32, render_device: &RenderDevice, palette: &Palette) {
        let made = self.icon.as_ref().map(|made| (made.dpi, made.palette));
        if icon_current(made, dpi, palette) {
            return;
        }
        let made = match OwnIcon::from_resource(dpi) {
            Some(icon) => Some(IconMade { _icon: icon, dpi, palette: None }),
            None => drawn_icon(dpi, render_device, palette).map(|icon| IconMade {
                _icon: icon,
                dpi,
                palette: Some(*palette),
            }),
        };
        if let Some(made) = &made {
            made._icon.set_on(window);
        }
        swap_in(&mut self.icon, &mut self.retired, made);
    }
}

/// The logo drawn as an icon, for a program that carries none.
fn drawn_icon(dpi: u32, render_device: &RenderDevice, palette: &Palette) -> Option<OwnIcon> {
    let (small, big) = icon_sides(dpi);
    let draw = |side| render_device.draw_pixels(side, dpi, |context| paint_own_icon(context, palette)).ok();
    draw(small).zip(draw(big)).and_then(|(small, big)| OwnIcon::new(&small, &big))
}

/// Whether an icon made for `made` (its scale, and its colours when drawn)
/// still fits a window at `dpi` in `palette`.
fn icon_current(made: Option<(u32, Option<Palette>)>, dpi: u32, palette: &Palette) -> bool {
    made.is_some_and(|(made_dpi, made_palette)| {
        made_dpi == dpi && made_palette.is_none_or(|made_palette| made_palette == *palette)
    })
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
    use super::{icon_current, swap_in};
    use crate::render::theme::Palette;

    #[test]
    fn the_icon_is_made_again_for_a_new_scale_or_a_drawn_one_s_palette_and_the_old_one_retires() {
        let corridor = Palette::CORRIDOR;
        assert!(!icon_current(None, 96, &corridor));
        assert!(icon_current(Some((96, Some(corridor))), 96, &corridor));
        assert!(!icon_current(Some((96, Some(corridor))), 144, &corridor));
        let mut other = corridor;
        other.accent = corridor.surface_base;
        assert!(!icon_current(Some((96, Some(corridor))), 96, &other));
        assert!(icon_current(Some((96, None)), 96, &other), "the program's own icon follows no colour");
        assert!(!icon_current(Some((96, None)), 144, &other));
        let (mut current, mut retired) = (Some(1), Some(0));
        swap_in(&mut current, &mut retired, Some(2));
        assert_eq!((current, retired), (Some(2), Some(1)));
        swap_in(&mut current, &mut retired, None);
        assert_eq!((current, retired), (Some(2), Some(1)), "a failed one keeps both");
    }
}
