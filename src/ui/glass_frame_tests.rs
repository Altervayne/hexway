//! The glass every test draws on, a frame to be looked at over anything, and
//! what in it is too faint to read.

// -- Std Imports --
use std::rc::Rc;

// -- Crate Imports --
use crate::render::theme::{AccentChoice, AccentPreset, GlassMaterial, GlassPanel, Ground, Rgb8, contrast_ratio, glass_panel};
use crate::render::{Color, DpiScale, LayerPainter, LogicalSize, RenderDevice, WrittenText, texts_of, without_text};

/// The least contrast of a text with what it stands on, and of its clearest
/// pixel in each stretch of `STRETCH`: thin strokes fall a little short.
const READ: f32 = 4.45;
/// The same for figures as large as a screen's number, in lines higher than
/// `LARGE`: their strokes are wide.
const READ_LARGE: f32 = 3.0;
const LARGE: f32 = 100.0;
const CLEAR: f32 = 3.6;
/// A few letters, in DIPs.
const STRETCH: f32 = 24.0;

pub(in crate::ui) fn every_glass() -> Vec<(String, Rc<GlassPanel>)> {
    let lens = |red, green, blue| GlassMaterial::Lens(Rgb8::new(red, green, blue));
    let materials =
        [("frosted", GlassMaterial::Frosted), ("smoked", GlassMaterial::Smoked), ("amber", lens(0xF2, 0x8C, 0x28)), ("cobalt", lens(0x15, 0x46, 0xFF))];
    let on = |ground: Ground| {
        materials.map(|(name, material)| {
            (format!("{name}-{ground:?}").to_lowercase(), Rc::new(glass_panel(material, ground, AccentChoice::Preset(AccentPreset::Corridor))))
        })
    };
    Ground::ALL.into_iter().flat_map(on).collect()
}

/// A frame, to be looked at over anything.
pub(in crate::ui) struct Frame {
    pub(in crate::ui) rows: Vec<u8>,
    pub(in crate::ui) size: [u32; 2],
    scale: DpiScale,
}

impl Frame {
    pub(in crate::ui) fn of(device: &RenderDevice, painter: &mut dyn LayerPainter, size: LogicalSize, dpi: u32) -> Frame {
        let scale = DpiScale::from_dots_per_inch(dpi);
        let size = [size.width, size.height].map(|length| scale.logical_to_physical(length) as u32);
        let drawn = device.draw_pixels_at((size[0], size[1]), dpi, |context| painter.paint_base(context));
        Frame { rows: drawn.expect("a frame").bytes().to_vec(), size, scale }
    }

    /// The pixel at `x`, `y`, in DIPs: blue, green, red and alpha.
    pub(in crate::ui) fn pixel(&self, x: f32, y: f32) -> [f32; 4] {
        self.at([x, y].map(|length| self.scale.logical_to_physical(length) as usize))
    }

    fn at(&self, [column, row]: [usize; 2]) -> [f32; 4] {
        let at = (row * self.size[0] as usize + column) * 4;
        std::array::from_fn(|channel| f32::from(self.rows[at + channel]))
    }

    /// The colour at `x`, `y` over the grey `behind`.
    pub(in crate::ui) fn shown(&self, x: f32, y: f32, behind: f32) -> Rgb8 {
        over(self.pixel(x, y), behind)
    }
}

fn over([blue, green, red, alpha]: [f32; 4], behind: f32) -> Rgb8 {
    let level = |own: f32| (own + behind * (255.0 - alpha) / 255.0).round().min(255.0) as u8;
    Rgb8::new(level(red), level(green), level(blue))
}

/// `ink` over `ground`.
fn laid(ink: Color, ground: Rgb8) -> Rgb8 {
    let own = Rgb8::from_color(ink);
    let mixed = |own: u8, below: u8| (f32::from(own) * ink.alpha + f32::from(below) * (1.0 - ink.alpha)).round() as u8;
    Rgb8::new(mixed(own.red, ground.red), mixed(own.green, ground.green), mixed(own.blue, ground.blue))
}

/// Every text of the frame `painter` draws that is not read over white or over
/// black: against each pixel it stands on, and as it came out. One a clip cuts
/// through, at the end of a list, is not judged. What is
/// written in `dimmed` is out of use, and not meant to be.
pub(in crate::ui) fn faint_texts(device: &RenderDevice, painter: &mut dyn LayerPainter, size: LogicalSize, dpi: u32, dimmed: Color) -> Vec<String> {
    faint_beyond(device, painter, size, dpi, (dimmed, &[]))
}

/// The same, less the texts that were `written` before something opened over
/// them.
pub(in crate::ui) fn faint_beyond(
    device: &RenderDevice,
    painter: &mut dyn LayerPainter,
    size: LogicalSize,
    dpi: u32,
    (dimmed, written): (Color, &[WrittenText]),
) -> Vec<String> {
    let (frame, texts) = texts_of(|| Frame::of(device, painter, size, dpi));
    let ground = without_text(|| Frame::of(device, painter, size, dpi));
    assert!(texts.iter().any(|text| !written.contains(text)), "nothing is written");
    let faint = |text: &WrittenText| [255.0, 0.0].into_iter().find_map(|behind| faint(text, &frame, &ground, behind));
    texts.iter().filter(|text| !text.cut && !written.contains(text) && text.color != dimmed && !text.text.trim().is_empty()).filter_map(faint).collect()
}

fn faint(text: &WrittenText, frame: &Frame, ground: &Frame, behind: f32) -> Option<String> {
    let px = |length: f32, most: u32| (frame.scale.logical_to_physical(length).max(0) as usize).min(most as usize);
    let columns: Vec<usize> = (px(text.bounds.left, frame.size[0])..px(text.bounds.right, frame.size[0])).collect();
    let rows = px(text.bounds.top + 2.0, frame.size[1])..px(text.bounds.bottom - 2.0, frame.size[1]);
    let stretch = frame.scale.logical_to_physical(STRETCH) as usize;
    let whole = (columns.len() / stretch).max(1) * stretch;
    let least = if text.bounds.height() > LARGE { READ_LARGE } else { READ };
    // Most of a ground is one colour, and reckoning a contrast is slow.
    let mut read_on = None;
    for (index, column) in columns.iter().enumerate() {
        for row in rows.clone() {
            let under = over(ground.at([*column, row]), behind);
            if read_on.replace(under) == Some(under) {
                continue;
            }
            let read = contrast_ratio(laid(text.color, under), under);
            if read < least {
                return Some(format!("{:?} over {behind}: {read:.2} on {under:?} at {index}, {row}", text.text));
            }
        }
    }
    for part in columns[..whole.min(columns.len())].chunks(stretch) {
        let pixels = part.iter().flat_map(|column| rows.clone().map(move |row| [*column, row]));
        let written = pixels.filter(|at| frame.at(*at) != ground.at(*at));
        let clearest = written.map(|at| contrast_ratio(over(frame.at(at), behind), over(ground.at(at), behind))).fold(1.0, f32::max);
        if clearest < CLEAR {
            return Some(format!("{:?} over {behind}: comes out at {clearest:.2} from {:?}", text.text, part.first()));
        }
    }
    None
}

/// `frames` side by side on `behind`, as red, green and blue rows.
pub(in crate::ui) fn sheet(frames: &[Frame], behind: fn(f32, f32) -> [f32; 3]) -> (Vec<u8>, u32, u32) {
    let width: u32 = frames.iter().map(|frame| frame.size[0]).sum();
    let height = frames.iter().map(|frame| frame.size[1]).max().unwrap_or(0);
    let mut rows = Vec::new();
    for y in 0..height {
        let mut left = 0;
        for frame in frames {
            for x in 0..frame.size[0] {
                let under = behind((left + x) as f32 / width as f32, y as f32 / height as f32);
                let at = ((y * frame.size[0] + x) * 4) as usize;
                let own = frame.rows.get(at..at + 4).filter(|_| y < frame.size[1]).unwrap_or(&[0; 4]);
                let through = 1.0 - f32::from(own[3]) / 255.0;
                rows.extend([2, 1, 0].map(|channel: usize| (f32::from(own[channel]) + under[2 - channel] * through).round().min(255.0) as u8));
            }
            left += frame.size[0];
        }
    }
    (rows, width, height)
}
