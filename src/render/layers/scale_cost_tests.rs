//! What a layer per icon would cost a frame, measured off screen: placing and
//! scaling each icon's visual and committing, and painting each icon's surface
//! once. The compositor's own work shows on a screen alone. Run by hand.

// -- Std Imports --
use std::time::Instant;

// -- Crate Imports --
use crate::platform::PhysicalSize;
use crate::render::composition::create_composition_surface;
use crate::render::frame::{FrameTarget, draw_frame};
use crate::render::opacity::SurfaceOpacity;
use crate::render::{Color, Fill, LogicalPoint, LogicalRect, RenderDevice, Shape};

const FRAMES: u32 = 200;

#[test]
#[ignore = "a measurement, run by hand"]
fn measure_a_layer_per_icon_placed_and_scaled() {
    let device = RenderDevice::new().expect("a render device");
    let composition = device.composition_device();
    for (icons, dpi) in [(10_usize, 96), (10, 144), (10, 192), (49, 96), (49, 144), (49, 192)] {
        let side = 72 * dpi / 96;
        let size = PhysicalSize { width: side, height: side };
        let painted = Instant::now();
        // SAFETY: visuals and transforms of this thread's composition device,
        // under a root no window shows.
        let layers = unsafe {
            let root = composition.CreateVisual().expect("a root");
            let mut layers = Vec::new();
            for _ in 0..icons {
                let surface = create_composition_surface(composition, size, SurfaceOpacity::Translucent).expect("a surface");
                let target = FrameTarget {
                    surface: &surface,
                    physical_size: size,
                    dpi,
                    opacity: SurfaceOpacity::Translucent,
                    window_origin: LogicalPoint { x: 0.0, y: 0.0 },
                };
                let bounds = LogicalRect { left: 0.0, top: 0.0, right: 72.0, bottom: 72.0 };
                let tile = Shape::RoundedRect { bounds, radius: 16.0 };
                draw_frame(device.device_context(), &device, target, Color::TRANSPARENT, |context| {
                    context.fill_shape(&tile, Fill::Solid(Color::from_rgb8(90, 120, 200)))
                })
                .expect("a painted icon");
                let visual = composition.CreateVisual().expect("a visual");
                let scale = composition.CreateScaleTransform().expect("a scale");
                visual.SetContent(&surface).expect("its content");
                visual.SetTransform(&scale).expect("its transform");
                root.AddVisual(&visual, false, None).expect("under the root");
                layers.push((visual, scale));
            }
            composition.Commit().expect("a commit");
            layers
        };
        let painted = painted.elapsed();
        let moved = Instant::now();
        for frame in 0..FRAMES {
            for (index, (visual, scale)) in layers.iter().enumerate() {
                let grown = 0.66 + (frame % 32) as f32 / 100.0;
                // SAFETY: setters on live objects of this thread's device.
                unsafe {
                    visual.SetOffsetX2(index as f32 * 56.0 + grown).expect("an offset");
                    visual.SetOffsetY2(40.0 - grown).expect("an offset");
                    scale.SetScaleX2(grown).expect("a scale");
                    scale.SetScaleY2(grown).expect("a scale");
                }
            }
            // SAFETY: commits this thread's device.
            unsafe { composition.Commit() }.expect("a commit");
        }
        println!("{icons} icons, {dpi} dpi: placed and committed in {:?}, painted once in {painted:?}", moved.elapsed() / FRAMES);
    }
}
