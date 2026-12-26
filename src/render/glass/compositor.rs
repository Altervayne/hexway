//! Windows' own compositor as the studio uses it: a lower target on a window
//! whose content is its topmost one, holding one sprite for each plate, filled
//! with what is behind the window through a blur, under a clip of the plate's
//! shape. The
//! compositor sends what is set on it by itself once the message being
//! handled is done, right after the content's own commit.

// -- Std Imports --
use std::cell::{Cell, RefCell};

// -- Windows Imports --
use windows::UI::Composition::Desktop::DesktopWindowTarget;
use windows::UI::Composition::{
    CompositionEffectFactory, CompositionEffectFactoryLoadStatus, CompositionEffectSourceParameter, Compositor,
    ContainerVisual, RectangleClip, SpriteVisual,
};
use windows::Win32::System::WinRT::Composition::ICompositorDesktopInterop;
use windows::core::{Interface, h};
use windows_numerics::{Vector2, Vector3};

// -- Crate Imports --
use super::bite::outline_clip;
use super::effect::blurred;
use super::plate::{PixelBlur, PlateFrame};
use super::studio::{GlassCompositor, GlassPane, GlassSprite};
use crate::platform::{ThreadQueue, WindowHandle};
use crate::render::Error;
use crate::render::device::hresult_code;

/// The blurs kept compiled: one per scale in use, so windows on several
/// screens share theirs.
const BLURS_KEPT: usize = 4;

pub struct WindowsCompositor {
    compositor: Compositor,
    /// The compiled blurs, the newest last.
    blurs: RefCell<Vec<CompiledBlur>>,
}

struct CompiledBlur {
    blur: PixelBlur,
    factory: CompositionEffectFactory,
    /// Whether the compositor said that it draws it. It compiles after it
    /// has answered, so the first frames may still not know.
    ready: Cell<bool>,
}

impl CompiledBlur {
    /// Whether the compositor said yes, rather than nothing yet.
    fn check(&self) -> windows::core::Result<bool> {
        if self.ready.get() {
            return Ok(true);
        }
        match self.factory.LoadStatus()? {
            CompositionEffectFactoryLoadStatus::Success => self.ready.set(true),
            CompositionEffectFactoryLoadStatus::Pending => {}
            _ => return Err(self.factory.ExtendedError().map_or_else(|error| error, windows::core::Error::from_hresult)),
        }
        Ok(self.ready.get())
    }
}

/// One window's target and the container its sprites are in.
pub struct WindowsPane {
    target: DesktopWindowTarget,
    plates: ContainerVisual,
}

/// One plate: what is behind it, blurred and cut. It carries the opacity
/// itself, for a container that fades would blur a picture of its own that
/// has nothing behind it.
pub struct WindowsSprite {
    sprite: SpriteVisual,
    clip: RectangleClip,
    /// Whether a bite's own clip stands in the place of `clip`.
    outlined: Cell<bool>,
}

fn glass_error(error: windows::core::Error) -> Error {
    Error::GlassFailed(hresult_code(&error))
}

impl WindowsCompositor {
    /// The effect of `blur`, compiled once and shared by every window, and
    /// whether the compositor said that it draws it.
    fn effect(&self, blur: PixelBlur) -> windows::core::Result<(CompositionEffectFactory, bool)> {
        let mut blurs = self.blurs.borrow_mut();
        if let Some(compiled) = blurs.iter().find(|compiled| compiled.blur == blur) {
            return compiled.check().map(|settled| (compiled.factory.clone(), settled));
        }
        let source = CompositionEffectSourceParameter::Create(h!("backdrop"))?.cast()?;
        let factory = self.compositor.CreateEffectFactory(&blurred(source, blur)?)?;
        let compiled = CompiledBlur { blur, factory: factory.clone(), ready: Cell::new(false) };
        let settled = compiled.check()?;
        if blurs.len() == BLURS_KEPT {
            blurs.remove(0);
        }
        blurs.push(compiled);
        Ok((factory, settled))
    }

    fn make_pane(&self, window: WindowHandle) -> windows::core::Result<WindowsPane> {
        let interop: ICompositorDesktopInterop = self.compositor.cast()?;
        // SAFETY: a live window of this thread. Not topmost: the content's
        // target is, and a window takes one of each.
        let target = unsafe { interop.CreateDesktopWindowTarget(window.hwnd(), false) }?;
        // The pane owns the target from here, so a failure below closes it.
        let plates = self.compositor.CreateContainerVisual().inspect_err(|_| drop(target.Close()))?;
        let pane = WindowsPane { target, plates };
        pane.target.SetRoot(&pane.plates)?;
        Ok(pane)
    }

    fn make_sprite(&self, pane: &WindowsPane, blur: PixelBlur) -> windows::core::Result<WindowsSprite> {
        let sprite = WindowsSprite {
            sprite: self.compositor.CreateSpriteVisual()?,
            clip: self.compositor.CreateRectangleClip()?,
            outlined: Cell::new(false),
        };
        sprite.sprite.SetClip(&sprite.clip)?;
        self.brush(&sprite, blur)?;
        pane.plates.Children()?.InsertAtTop(&sprite.sprite)?;
        Ok(sprite)
    }

    fn brush(&self, sprite: &WindowsSprite, blur: PixelBlur) -> windows::core::Result<()> {
        let brush = self.effect(blur)?.0.CreateBrush()?;
        brush.SetSourceParameter(h!("backdrop"), &self.compositor.CreateBackdropBrush()?)?;
        sprite.sprite.SetBrush(&brush)
    }
}

impl GlassCompositor for WindowsCompositor {
    type Queue = ThreadQueue;
    type Pane = WindowsPane;
    type Sprite = WindowsSprite;

    fn join_thread() -> Result<ThreadQueue, Error> {
        ThreadQueue::join().map_err(glass_error)
    }

    fn start() -> Result<WindowsCompositor, Error> {
        let compositor = Compositor::new().map_err(glass_error)?;
        Ok(WindowsCompositor { compositor, blurs: RefCell::default() })
    }

    fn pane(&self, window: WindowHandle) -> Result<WindowsPane, Error> {
        self.make_pane(window).map_err(glass_error)
    }

    fn sprite(&self, pane: &WindowsPane, blur: PixelBlur) -> Result<WindowsSprite, Error> {
        self.make_sprite(pane, blur).map_err(glass_error)
    }

    fn fill(&self, sprite: &WindowsSprite, blur: PixelBlur) -> Result<(), Error> {
        self.brush(sprite, blur).map_err(glass_error)
    }

    fn prepare(&self, blur: PixelBlur) -> Result<bool, Error> {
        self.effect(blur).map(|(_, settled)| settled).map_err(glass_error)
    }

    fn settled(&self) -> Result<bool, Error> {
        let blurs = self.blurs.borrow();
        blurs.iter().try_fold(true, |settled, compiled| Ok(compiled.check()? && settled)).map_err(glass_error)
    }

    fn answers(&self) -> bool {
        self.compositor.CreateContainerVisual().is_ok()
    }
}

impl GlassPane for WindowsPane {
    fn shift(&self, offset: (f32, f32)) -> Result<(), Error> {
        self.plates.SetOffset(Vector3 { X: offset.0, Y: offset.1, Z: 0.0 }).map_err(glass_error)
    }
}

/// The four radii as the clip takes them.
struct ClipRadii {
    top_left: Vector2,
    top_right: Vector2,
    bottom_right: Vector2,
    bottom_left: Vector2,
}

fn clip_radii(frame: &PlateFrame) -> ClipRadii {
    let round = |radius| Vector2 { X: radius, Y: radius };
    let corners = frame.radii;
    ClipRadii {
        top_left: round(corners.top_left),
        top_right: round(corners.top_right),
        bottom_right: round(corners.bottom_right),
        bottom_left: round(corners.bottom_left),
    }
}

impl GlassSprite for WindowsSprite {
    fn cut(&self, frame: &PlateFrame) -> Result<(), Error> {
        let clip = &self.clip;
        let [left, top, right, bottom] = frame.clip.map(|edge| edge as f32);
        let radii = clip_radii(frame);
        let offset = Vector3 { X: frame.offset.0 as f32, Y: frame.offset.1 as f32, Z: 0.0 };
        let cut = || {
            self.sprite.SetOffset(offset)?;
            self.sprite.SetSize(Vector2 { X: frame.size.0 as f32, Y: frame.size.1 as f32 })?;
            clip.SetLeft(left)?;
            clip.SetTop(top)?;
            clip.SetRight(right)?;
            clip.SetBottom(bottom)?;
            clip.SetTopLeftRadius(radii.top_left)?;
            clip.SetTopRightRadius(radii.top_right)?;
            clip.SetBottomRightRadius(radii.bottom_right)?;
            clip.SetBottomLeftRadius(radii.bottom_left)?;
            if let Some(outline) = outline_clip(&self.sprite.Compositor()?, frame)? {
                self.outlined.set(true);
                self.sprite.SetClip(&outline)?;
            } else if self.outlined.take() {
                self.sprite.SetClip(clip)?;
            }
            Ok(())
        };
        cut().map_err(glass_error)
    }

    fn fade(&self, opacity: f32) -> Result<(), Error> {
        self.sprite
            .SetIsVisible(opacity > 0.0)
            .and_then(|()| self.sprite.SetOpacity(opacity))
            .map_err(glass_error)
    }
}

impl Drop for WindowsPane {
    /// Take the glass off its window at once, so another may take its place.
    fn drop(&mut self) {
        let _ = self.target.Close();
    }
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::clip_radii;
    use crate::platform::PhysicalSize;
    use crate::render::glass::plate::{GlassBlur, GlassCorners, GlassPlate};
    use crate::render::{LogicalPoint, LogicalRect};

    #[test]
    fn each_corner_of_a_plate_reaches_the_clip_s_own() {
        let corners = GlassCorners { top_left: 1.0, top_right: 2.0, bottom_right: 3.0, bottom_left: 4.0 };
        let bounds = LogicalRect { left: 0.0, top: 0.0, right: 200.0, bottom: 100.0 };
        let blur = GlassBlur { deviation: 30.0, saturation: 1.0 }.at(192);
        let (origin, size) = (LogicalPoint { x: 0.0, y: 0.0 }, PhysicalSize { width: 400, height: 200 });
        let radii = clip_radii(&GlassPlate::over(bounds, corners).frame(blur, origin, 192, size));
        let across = [radii.top_left.X, radii.top_right.X, radii.bottom_right.X, radii.bottom_left.X];
        let down = [radii.top_left.Y, radii.top_right.Y, radii.bottom_right.Y, radii.bottom_left.Y];
        assert_eq!((across, down), ([2.0, 4.0, 6.0, 8.0], [2.0, 4.0, 6.0, 8.0]));
        // What each is handed to, for no test here may start a compositor.
        let source = include_str!("compositor.rs");
        for (setter, corner) in
            [("TopLeft", "top_left"), ("TopRight", "top_right"), ("BottomRight", "bottom_right"), ("BottomLeft", "bottom_left")]
        {
            assert!(source.contains(&format!("clip.Set{setter}Radius(radii.{corner})")), "{setter}");
        }
    }
}
