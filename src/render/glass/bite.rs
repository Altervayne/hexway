//! The outlines a clip of four rounded corners cannot give, drawn as a path
//! and handed to the compositor: a plate with a circle taken out of its top
//! edge, and a bar with what hangs from it. Only such a plate pays for it.

// -- Windows Imports --
use windows::Graphics::{IGeometrySource2D, IGeometrySource2D_Impl};
use windows::UI::Composition::{CompositionClip, CompositionPath, Compositor};
use windows::Win32::Foundation::E_NOTIMPL;
use windows::Win32::Graphics::Direct2D::{D2D1_FACTORY_TYPE_SINGLE_THREADED, D2D1CreateFactory, ID2D1Factory, ID2D1Factory1, ID2D1Geometry};
use windows::Win32::System::WinRT::Graphics::Direct2D::{IGeometrySource2DInterop, IGeometrySource2DInterop_Impl};
use windows::core::{Interface, Ref, Result, implement};

// -- Crate Imports --
use super::plate::{GlassCorners, PlateFrame};
use crate::render::canvas_path::OwnedPath;
use crate::render::geometry::{LogicalPoint, LogicalSize};

/// A geometry as the compositor takes one.
#[implement(IGeometrySource2D, IGeometrySource2DInterop)]
struct Outline(ID2D1Geometry);

impl IGeometrySource2D_Impl for Outline_Impl {}

impl IGeometrySource2DInterop_Impl for Outline_Impl {
    fn GetGeometry(&self) -> Result<ID2D1Geometry> {
        Ok(self.0.clone())
    }

    fn TryGetGeometryUsingFactory(&self, _factory: Ref<ID2D1Factory>) -> Result<ID2D1Geometry> {
        Err(E_NOTIMPL.into())
    }
}

/// `geometry` as the compositor's own path.
pub(super) fn composition_path(geometry: ID2D1Geometry) -> Result<CompositionPath> {
    let source: IGeometrySource2D = Outline(geometry).into();
    CompositionPath::Create(&source)
}

/// A bar's own row and what hangs from it, as wide as the plate.
fn hanging_outline(frame: &PlateFrame) -> Option<OwnedPath> {
    frame.hanging.map(|hanging| hanging.ground_path(frame.clip[2] as f32))
}

/// The clip of `frame` along an outline of its own, or with its bite taken
/// out; `None` when it has neither.
pub(super) fn outline_clip(compositor: &Compositor, frame: &PlateFrame) -> Result<Option<CompositionClip>> {
    let Some(path) = hanging_outline(frame).or_else(|| bitten_outline(frame)) else {
        return Ok(None);
    };
    let geometry = compositor.CreatePathGeometryWithPath(&composition_path(geometry_of(&path)?)?)?;
    compositor.CreateGeometricClipWithGeometry(&geometry)?.cast().map(Some)
}

fn geometry_of(path: &OwnedPath) -> Result<ID2D1Geometry> {
    // SAFETY: a factory for this thread, which the geometry keeps alive.
    let factory: ID2D1Factory1 = unsafe { D2D1CreateFactory(D2D1_FACTORY_TYPE_SINGLE_THREADED, None) }?;
    path.geometry(&factory).map_err(|_| windows::core::Error::from(E_NOTIMPL))?.cast()
}

/// The outline of `frame` in its sprite's pixels, dipping under the bite;
/// `None` where that does not reach across the top edge between the corners.
fn bitten_outline(frame: &PlateFrame) -> Option<OwnedPath> {
    let [left, top, right, bottom] = frame.clip.map(|edge| edge as f32);
    let [bite_left, bite_top, bite_right, _] = frame.bite?.map(|edge| edge as f32);
    let radius = (bite_right - bite_left) / 2.0;
    let (middle, down) = ((bite_left + bite_right) / 2.0, bite_top + radius - top);
    let half = (radius * radius - down * down).sqrt();
    let GlassCorners { top_left, top_right, bottom_right, bottom_left } = frame.radii;
    // A number no root gives is never past the corner.
    if !(half > 0.0 && middle - half >= left + top_left && middle + half <= right - top_right) {
        return None;
    }
    let at = |x: f32, y: f32| LogicalPoint { x, y };
    let round = |radius: f32| LogicalSize { width: radius, height: radius };
    let mut path = OwnedPath::new();
    path.move_to(at(left + top_left, top)).line_to(at(middle - half, top));
    path.arc_to(at(middle + half, top), round(radius), 0.0, false, down > 0.0);
    path.line_to(at(right - top_right, top)).arc_to(at(right, top + top_right), round(top_right), 0.0, true, false);
    path.line_to(at(right, bottom - bottom_right)).arc_to(at(right - bottom_right, bottom), round(bottom_right), 0.0, true, false);
    path.line_to(at(left + bottom_left, bottom)).arc_to(at(left, bottom - bottom_left), round(bottom_left), 0.0, true, false);
    path.line_to(at(left, top + top_left)).arc_to(at(left + top_left, top), round(top_left), 0.0, true, false).close();
    Some(path)
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::{bitten_outline, geometry_of, hanging_outline};
    use crate::platform::PhysicalSize;
    use crate::render::glass::plate::{GlassBlur, GlassCorners, GlassPlate, PlateFrame};
    use crate::render::{Hanging, LogicalPoint, LogicalRect};
    use windows_numerics::{Matrix3x2, Vector2};

    /// Start as its notch bites it, over `overhang` DIPs of margin.
    fn bitten(dpi: u32, overhang: f32, flush: bool) -> PlateFrame {
        let radius = overhang + 4.0;
        let plate = GlassPlate {
            bounds: LogicalRect { left: 0.0, top: 0.0, right: 856.0, bottom: 440.0 },
            corners: GlassCorners { top_left: 12.0, top_right: 12.0, bottom_right: if flush { 0.0 } else { 12.0 }, bottom_left: 12.0 },
            bite: Some(LogicalRect { left: 728.0 - radius, top: -radius, right: 728.0 + radius, bottom: radius }),
            hanging: None,
        };
        let blur = GlassBlur { deviation: 30.0, saturation: 1.0 }.at(dpi);
        plate.frame(blur, LogicalPoint { x: 0.0, y: overhang }, dpi, PhysicalSize { width: 4000, height: 3000 })
    }

    #[test]
    fn the_outline_holds_the_plate_and_neither_its_bite_nor_its_round_corners() {
        for dpi in [96, 120, 144, 168, 192] {
            for overhang in [22.0, 28.0, 36.0] {
                let frame = bitten(dpi, overhang, true);
                let geometry = geometry_of(&bitten_outline(&frame).expect("a bite")).expect("a geometry");
                let scale = dpi as f32 / 96.0;
                let holds = |x: f32, y: f32| {
                    let at = Vector2 { X: x * scale, Y: (y + overhang) * scale };
                    // SAFETY: a closed geometry and plain values.
                    unsafe { geometry.FillContainsPoint(at, Some(&Matrix3x2::identity()), 0.1) }.expect("an answer").as_bool()
                };
                let radius = overhang + 4.0;
                let name = format!("{dpi}, {overhang}");
                for (x, y) in [(728.0, radius + 1.5), (728.0 - radius - 1.5, 1.0), (728.0 + radius + 1.5, 1.0), (20.0, 20.0), (854.0, 438.0)] {
                    assert!(holds(x, y), "{name}: {x}, {y} is glass");
                }
                for (x, y) in [(728.0, radius - 1.5), (728.0, 1.0), (728.0 - radius + 1.5, 1.0), (728.0, -4.0), (1.0, 1.0), (1.0, 439.0)] {
                    assert!(!holds(x, y), "{name}: {x}, {y} is not");
                }
            }
        }
    }

    #[test]
    fn what_hangs_from_a_bar_is_glass_at_every_scale_and_nothing_beside_it_is() {
        let at = |x: f32, y: f32| LogicalPoint { x, y };
        let (top, foot) = (at(446.0, 31.0), at(446.0, 39.0));
        let hanging = Hanging { line: 31.0, middle: 512.0, left: [top, top, top, top, foot, foot, foot, foot] };
        let bounds = LogicalRect { left: 0.0, top: 0.0, right: 1024.0, bottom: 72.0 };
        let plate = GlassPlate { hanging: Some(hanging), ..GlassPlate::over(bounds, GlassCorners::SQUARE) };
        for dpi in [96, 120, 144, 168, 192] {
            let blur = GlassBlur { deviation: 30.0, saturation: 1.0 }.at(dpi);
            let frame = plate.frame(blur, at(0.0, 0.0), dpi, PhysicalSize { width: 4000, height: 300 });
            let geometry = geometry_of(&hanging_outline(&frame).expect("an outline")).expect("a geometry");
            let scale = dpi as f32 / 96.0;
            let holds = |x: f32, y: f32| {
                // From the sprite's own corner, which the blur stands off.
                let at = Vector2 { X: x * scale - frame.offset.0 as f32, Y: y * scale - frame.offset.1 as f32 };
                // SAFETY: a closed geometry and plain values.
                unsafe { geometry.FillContainsPoint(at, Some(&Matrix3x2::identity()), 0.1) }.expect("an answer").as_bool()
            };
            for (x, y) in [(1.0, 1.0), (1023.0, 30.0), (512.0, 38.0), (447.0, 37.0), (577.0, 37.0)] {
                assert!(holds(x, y), "{dpi}: {x}, {y} is glass");
            }
            for (x, y) in [(445.0, 33.0), (579.0, 33.0), (512.0, 40.0), (10.0, 32.0)] {
                assert!(!holds(x, y), "{dpi}: {x}, {y} is not");
            }
        }
    }

    #[test]
    fn a_plate_nothing_bites_keeps_its_four_corners() {
        let whole = PlateFrame { bite: None, ..bitten(96, 28.0, false) };
        assert!(bitten_outline(&whole).is_none() && hanging_outline(&whole).is_none());
        for beside in [[700, -200, 760, -140], [-20, 0, 40, 60], [840, 0, 900, 60], [700, 300, 760, 360], [700, 0, 700, 0]] {
            assert!(bitten_outline(&PlateFrame { bite: Some(beside), ..whole }).is_none(), "{beside:?}");
        }
    }
}
