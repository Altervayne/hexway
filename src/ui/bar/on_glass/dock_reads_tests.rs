//! What a dock on glass shows, measured on the pixels it draws, over white,
//! black, pure colours and a busy wallpaper: its marks against the glass they
//! stand on, and the letters, the count and the logo against their tiles.

// -- Std Imports --
use std::rc::Rc;

// -- Crate Imports --
use super::on_glass_tests::{WIDTH, bar_on, every_glass, height};
use super::picture_tests::{composed, wallpaper};
use crate::config::{BarStyle, WindowButtons};
use crate::render::theme::{GlassBar, Palette, Rgb8, contrast_ratio};
use crate::render::{DpiScale, LogicalRect, RenderDevice};
use crate::ui::bar::Bar;
use crate::ui::bar::dock::{back_plate_rect, lay_tests::dock_spec};
use crate::ui::bar::layout::PlacedElement;
use crate::ui::bar::pointer::PointerEvent;
use crate::ui::bar::spec::ModuleKind;
use crate::ui::bar::window_list::{CallKind, CallShown, LaneState, OVERFLOW_KEY, ProgressShown};
use crate::ui::bar::window_list_pointer_tests::{centre, slot, view};

/// A dock with one of each: a plain app (1), the one in front (2), three
/// windows (3) with the pointer on it, an error (5), a pause (6), a call for
/// attention (7), and Start open.
pub(super) fn busy_dock(device: &RenderDevice, glass: &Rc<GlassBar>) -> Bar {
    let mut bar = bar_on(dock_spec(BarStyle::Premium), Some(glass));
    composed(device, &mut bar, &glass.dock, 96);
    let at = centre(&bar, 3);
    bar.on_mouse(PointerEvent::Moved { position: at });
    bar.set_start_open(true);
    bar
}

/// A frame of a dock, to be looked at over anything.
pub(super) struct Frame {
    rows: Vec<u8>,
    size: [u32; 2],
    pub(super) scale: DpiScale,
}

/// What is behind the dock where a frame is looked at.
pub(super) type Behind = fn(f32, f32) -> [f32; 3];

pub(super) const BEHIND: [(&str, Behind); 6] = [
    ("white", |_, _| [255.0; 3]),
    ("black", |_, _| [0.0; 3]),
    ("red", |_, _| [255.0, 0.0, 0.0]),
    ("yellow", |_, _| [255.0, 255.0, 0.0]),
    ("blue", |_, _| [0.0, 0.0, 255.0]),
    ("a busy wallpaper", wallpaper),
];

impl Frame {
    pub(super) fn of(device: &RenderDevice, bar: &mut Bar, palette: &Palette, dpi: u32) -> Frame {
        let (rows, size) = composed(device, bar, palette, dpi);
        Frame { rows, size, scale: DpiScale::from_dots_per_inch(dpi) }
    }

    pub(super) fn pixel(&self, x: f32, y: f32) -> [u8; 4] {
        let [column, row] = [x, y].map(|length| self.scale.logical_to_physical(length) as usize);
        let at = (row * self.size[0] as usize + column) * 4;
        self.rows[at..at + 4].try_into().expect("a pixel")
    }

    /// The colour at `x`, `y` over `behind`, as the compositor blends it.
    pub(super) fn shown(&self, (x, y): (f32, f32), behind: Behind) -> Rgb8 {
        let [blue, green, red, alpha] = self.pixel(x, y).map(f32::from);
        let under = behind(x / WIDTH as f32, y / 128.0);
        let level = |own: f32, under: f32| (own + under * (255.0 - alpha) / 255.0).round().min(255.0) as u8;
        Rgb8::new(level(red, under[0]), level(green, under[1]), level(blue, under[2]))
    }

    /// The contrast of the mark under `column` with the glass beside it.
    fn mark(&self, column: LogicalRect, behind: Behind) -> f32 {
        let (middle, row) = ((column.left + column.right) / 2.0, column.bottom - 7.0);
        let beside = self.shown((column.left + 3.0, row), behind);
        contrast_ratio(self.shown((middle, row), behind), beside)
    }

    /// The contrast of what is written in the middle of `tile`, at its
    /// clearest, with the tile beside it.
    fn written(&self, tile: LogicalRect, behind: Behind) -> f32 {
        let step = self.scale.device_pixel();
        let (middle, half) = ((tile.left + tile.right) / 2.0, tile.width() * 0.36);
        let mut most = 1.0_f32;
        for row in 0..(16.0 / step) as u32 {
            let y = (tile.top + tile.bottom) / 2.0 - 8.0 + row as f32 * step;
            let ground = self.shown((middle - half, y), behind);
            for column in 0..(half * 1.8 / step) as u32 {
                let x = middle - half * 0.9 + column as f32 * step;
                most = most.max(contrast_ratio(self.shown((x, y), behind), ground));
            }
        }
        most
    }
}

fn element(bar: &Bar, wanted: impl Fn(&PlacedElement) -> bool) -> PlacedElement {
    *bar.layout.elements.iter().find(|element| wanted(element)).expect("it is laid out")
}

fn button(bar: &Bar, key: u64) -> LogicalRect {
    element(bar, |element| element.kind == ModuleKind::WindowList && element.path.item == key).visual
}

/// The icon's own box in its column.
fn tile(bar: &Bar, column: LogicalRect) -> LogicalRect {
    let (_, step) = bar.layout.dock_plate().expect("a plate");
    let plate = back_plate_rect(column, step);
    LogicalRect { left: plate.left + 4.0, top: plate.top + 4.0, right: plate.right - 4.0, bottom: plate.bottom - 4.0 }
}

#[test]
fn every_call_has_its_ring_with_progress_too_and_the_app_in_front_has_none() {
    let device = RenderDevice::new().expect("a render device");
    let kinds = [(CallKind::Error, LaneState::Error), (CallKind::Paused, LaneState::Paused)];
    for (name, glass) in every_glass() {
        let mut bar = bar_on(dock_spec(BarStyle::Premium), Some(&glass));
        let mut slots: Vec<_> = (1..=4).map(|key| slot(key, "App")).collect();
        for (index, (kind, state)) in kinds.into_iter().enumerate() {
            slots[index].badge.call = Some(CallShown { kind, breath: None });
            slots[index].badge.progress = Some(ProgressShown { state, value: Some(30_000) });
        }
        slots[2].attention = true;
        slots[3].active = true;
        slots[3].badge = slots[0].badge;
        bar.set_window_list(view(slots, WindowButtons::Icons));
        let frame = Frame::of(&device, &mut bar, &glass.dock, 144);
        let ring = |key: u64| {
            let tile = tile(&bar, button(&bar, key));
            let [blue, green, red, alpha] = frame.pixel(tile.left - 2.0, (tile.top + tile.bottom) / 2.0);
            (Rgb8::new(red, green, blue), alpha)
        };
        for (key, colour) in [(1, glass.rings.error), (2, glass.rings.paused), (3, glass.rings.attention)] {
            // The tile's own soft shadow lies on the ring's inner side.
            let ((drawn, alpha), wanted) = (ring(key), Rgb8::from_color(colour));
            let near = [(drawn.red, wanted.red), (drawn.green, wanted.green), (drawn.blue, wanted.blue)];
            assert!(alpha == 255 && near.iter().all(|(one, other)| one.abs_diff(*other) <= 40), "{name}: ring {key}, {drawn:?} for {wanted:?}");
        }
        assert!(ring(4).1 < 255, "{name}: the app in front");
    }
}

#[test]
fn every_mark_letter_and_count_a_dock_draws_reads_over_anything() {
    let device = RenderDevice::new().expect("a render device");
    for (name, glass) in every_glass() {
        let mut bar = busy_dock(&device, &glass);
        assert_eq!(height(&bar.spec), 128.0);
        let mut full = bar_on(dock_spec(BarStyle::Premium), Some(&glass));
        full.set_window_list(view((1..=60).map(|key| slot(key, "App")).collect(), WindowButtons::Icons));
        for dpi in [144, 192] {
            let (frame, folded) = (Frame::of(&device, &mut bar, &glass.dock, dpi), Frame::of(&device, &mut full, &glass.dock, dpi));
            let start = tile(&bar, element(&bar, |element| element.kind == ModuleKind::StartButton).visual);
            for (over, behind) in BEHIND {
                let marks = [(1, "one window"), (2, "the app in front"), (3, "three, hovered"), (5, "an error"), (6, "a pause"), (7, "attention")];
                for (key, what) in marks {
                    let column = button(&bar, key);
                    let (mark, letter) = (frame.mark(column, behind), frame.written(tile(&bar, column), behind));
                    assert!(mark >= 3.0, "{name} {dpi} over {over}: the mark of {what} {mark:.2}");
                    assert!(letter >= 4.5, "{name} {dpi} over {over}: the letter of {what} {letter:.2}");
                }
                let count = folded.written(tile(&full, button(&full, OVERFLOW_KEY)), behind);
                assert!(count >= 4.5, "{name} {dpi} over {over}: the count {count:.2}");
                let logo = frame.written(start, behind);
                assert!(logo >= 3.0, "{name} {dpi} over {over}: the logo {logo:.2}");
            }
            for column in [button(&bar, 1), button(&bar, 2), button(&bar, 3), button(&bar, 5)] {
                let tile = tile(&bar, column);
                let alpha = frame.pixel(tile.left + 10.0, tile.top + 10.0)[3];
                assert_eq!(alpha, 255, "{name} {dpi}: a tile lets nothing through");
            }
        }
    }
}
