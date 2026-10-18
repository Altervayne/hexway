//! The cue an icon box shows while its image is on its way: the box keeps its
//! plate, and once the wait passes 150 ms a small arc turns above it on the
//! compositor, stopping when the image lands or after its last turn. A box
//! whose image will not come shows its placeholder instead. A window gathers
//! the waiting boxes as it draws, the base and each painted layer apart, and
//! places one spinning layer per image just above what drew it; each is keyed
//! by its image, so a redraw never restarts a spinner.

// -- Std Imports --
use std::time::Duration;

// -- Crate Imports --
use crate::render::{
    Color, Error as RenderError, Glyph, GlyphFinish, GlyphStep, LayerKey, LayerMotion, LayerScene,
    LayerSpec, LogicalRect, RenderContext,
};

/// Three quarters of a circle, from the top round to the left.
const ARC: Glyph = Glyph {
    canvas: 16.0,
    steps: &[
        GlyphStep::Move(8.0, 2.0),
        GlyphStep::Arc {
            x: 2.0,
            y: 8.0,
            radius: 6.0,
            clockwise: true,
            large: true,
        },
    ],
    parts: &[],
};

/// Spinner layers take keys whose top two bits are 01, a range no window's
/// own keys reach.
const SPINNER_RANGE: u32 = 0x4000_0000;
const SPINNER_MASK: u32 = 0x3FFF_FFFF;
/// The most spinners a window shows at once.
const MOST_SPINNERS: usize = 32;
const SPIN_PERIOD: Duration = Duration::from_millis(800);
const SPIN_TURNS: u32 = 40;
const SPIN_DELAY: Duration = Duration::from_millis(150);

/// A box waiting for an image, by the image's key, in window DIPs.
type Waiting = (u64, LogicalRect);

/// Whether a waiting box gets its spinner, by what drew it (the base is
/// `None`) and where it rests.
pub(in crate::ui) type Shown<'a> = dyn Fn(Option<LayerKey>, LogicalRect) -> bool + 'a;

/// Whether the image `key` is still on its way into `bounds`; noted for the
/// window's spinner when it is. An image that will not come is not waited
/// for: its box shows its placeholder.
pub(in crate::ui) fn waits_for(
    context: &mut RenderContext<'_>,
    key: u64,
    bounds: LogicalRect,
) -> bool {
    if context.image_failed(key) {
        return false;
    }
    context.note_loading(key, bounds);
    true
}

fn spinner_key(image: u64) -> LayerKey {
    LayerKey(SPINNER_RANGE | (image as u32 & SPINNER_MASK))
}

fn is_spinner(key: LayerKey) -> bool {
    key.0 & !SPINNER_MASK == SPINNER_RANGE
}

/// The boxes a window's frames left waiting, by what drew them: the base
/// (`None`) or a painted layer.
#[derive(Debug, Default)]
pub(in crate::ui) struct LoadingBoxes {
    drawn: Vec<(Option<LayerKey>, Vec<Waiting>)>,
    /// A layer's boxes changed after the scene was made.
    changed: bool,
    /// The last scene made, for settling it after the layers paint.
    scene: Option<LayerScene>,
}

impl LoadingBoxes {
    /// Take the boxes `context` noted while `host` drew.
    pub(in crate::ui) fn take_from(
        &mut self,
        host: Option<LayerKey>,
        context: &mut RenderContext<'_>,
    ) {
        self.record(host, context.take_loading());
    }

    /// Hold `boxes` as what `host` drew; a painted layer's change leaves the
    /// scene to settle again.
    fn record(&mut self, host: Option<LayerKey>, boxes: Vec<Waiting>) {
        match self
            .drawn
            .iter_mut()
            .find(|(drawn_by, _)| *drawn_by == host)
        {
            Some((_, held)) if *held == boxes => {}
            Some((_, held)) => {
                *held = boxes;
                self.changed |= host.is_some();
            }
            None if boxes.is_empty() => {}
            None => {
                self.drawn.push((host, boxes));
                self.changed |= host.is_some();
            }
        }
    }

    /// Place a spinner per waiting image in `layers`, just above what drew
    /// it, for each box `shown` keeps by its drawer and its place; any
    /// spinners already there go first.
    pub(in crate::ui) fn place(&mut self, layers: &mut Vec<LayerSpec>, shown: &Shown<'_>) {
        layers.retain(|layer| !is_spinner(layer.key));
        let mut placed: Vec<LayerKey> = Vec::new();
        for (host, boxes) in &self.drawn {
            let at = match host {
                None => 0,
                Some(key) => match layers.iter().position(|layer| layer.key == *key) {
                    Some(index) => index + 1,
                    None => continue,
                },
            };
            let mut spinners = Vec::new();
            for (image, bounds) in boxes {
                let key = spinner_key(*image);
                if !shown(*host, *bounds) || placed.contains(&key) || placed.len() >= MOST_SPINNERS
                {
                    continue;
                }
                placed.push(key);
                let motion = LayerMotion::Spin {
                    period: SPIN_PERIOD,
                    turns: SPIN_TURNS,
                    delay: SPIN_DELAY,
                    generation: 0,
                };
                spinners.push(LayerSpec::painted(key, *bounds, false).with_motion(motion));
            }
            layers.splice(at..at, spinners);
        }
        self.changed = false;
        self.scene = Some(LayerScene {
            layers: layers.clone(),
        });
    }

    /// The last scene with its spinners placed again, when a layer's boxes
    /// changed as it painted.
    pub(in crate::ui) fn settled(&mut self, shown: &Shown<'_>) -> Option<LayerScene> {
        if !self.changed {
            return None;
        }
        let mut layers = self.scene.take()?.layers;
        self.place(&mut layers, shown);
        Some(LayerScene { layers })
    }

    /// Paint the spinner `key` in `color`; whether it is one of these.
    pub(in crate::ui) fn paint(
        &self,
        key: LayerKey,
        context: &mut RenderContext<'_>,
        color: Color,
        finish: GlyphFinish,
    ) -> Result<bool, RenderError> {
        if !is_spinner(key) {
            return Ok(false);
        }
        let found = self
            .drawn
            .iter()
            .flat_map(|(_, boxes)| boxes.iter())
            .find(|(image, _)| spinner_key(*image) == key);
        if let Some((_, bounds)) = found {
            let inset = (bounds.width() * 0.25).round();
            let arc = LogicalRect {
                left: bounds.left + inset,
                top: bounds.top + inset,
                right: bounds.right - inset,
                bottom: bounds.bottom - inset,
            };
            context.stroke_glyph(&ARC, arc, color, finish)?;
        }
        Ok(true)
    }
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::{LoadingBoxes, MOST_SPINNERS, is_spinner, spinner_key, waits_for};
    use crate::render::{LayerKey, LayerSpec, LogicalRect, RenderDevice};

    fn rect(left: f32) -> LogicalRect {
        LogicalRect {
            left,
            top: 0.0,
            right: left + 32.0,
            bottom: 32.0,
        }
    }

    #[test]
    fn spinners_sit_just_above_what_drew_them_once_per_image() {
        let page = LayerKey(1);
        let mut boxes = LoadingBoxes::default();
        boxes.drawn.push((None, vec![(10, rect(0.0))]));
        boxes
            .drawn
            .push((Some(page), vec![(11, rect(40.0)), (10, rect(80.0))]));
        let mut layers = vec![
            LayerSpec::painted(page, rect(0.0), false),
            LayerSpec::painted(LayerKey(5), rect(0.0), false),
        ];
        boxes.place(&mut layers, &|_, _| true);
        let keys: Vec<LayerKey> = layers.iter().map(|layer| layer.key).collect();
        assert_eq!(
            keys,
            vec![spinner_key(10), page, spinner_key(11), LayerKey(5)],
            "the image already spinning is not placed twice"
        );
        boxes.place(&mut layers, &|host, _| host.is_none());
        assert_eq!(
            layers.iter().filter(|layer| is_spinner(layer.key)).count(),
            1
        );
        assert!(!is_spinner(page) && !is_spinner(LayerKey(0x0FFF_FFFF)));
    }

    #[test]
    fn only_a_layer_whose_boxes_changed_settles_the_scene_again() {
        let mut boxes = LoadingBoxes::default();
        let mut layers = vec![LayerSpec::painted(LayerKey(1), rect(0.0), false)];
        boxes.place(&mut layers, &|_, _| true);
        assert!(boxes.settled(&|_, _| true).is_none());
        boxes.drawn.push((Some(LayerKey(1)), vec![(3, rect(0.0))]));
        boxes.changed = true;
        let settled = boxes.settled(&|_, _| true).expect("a settled scene");
        assert_eq!(settled.layers.len(), 2);
        assert!(boxes.settled(&|_, _| true).is_none(), "settled once");
    }

    #[test]
    fn a_layer_that_draws_new_boxes_settles_the_scene_and_the_base_never_does() {
        let mut boxes = LoadingBoxes::default();
        let mut layers = vec![LayerSpec::painted(LayerKey(1), rect(0.0), false)];
        boxes.place(&mut layers, &|_, _| true);
        boxes.record(None, vec![(3, rect(0.0))]);
        assert!(boxes.settled(&|_, _| true).is_none(), "the base draws before the scene");
        boxes.record(Some(LayerKey(1)), vec![(4, rect(40.0))]);
        assert!(boxes.settled(&|_, _| true).is_some(), "a new box");
        boxes.record(Some(LayerKey(1)), vec![(4, rect(40.0))]);
        assert!(boxes.settled(&|_, _| true).is_none(), "the same boxes again");
        boxes.record(Some(LayerKey(1)), vec![(4, rect(80.0))]);
        assert!(boxes.settled(&|_, _| true).is_some(), "a box moved");
    }

    #[test]
    fn a_window_shows_at_most_its_cap_of_spinners() {
        let mut boxes = LoadingBoxes::default();
        let waiting = (0..40).map(|image| (image, rect(image as f32 * 40.0))).collect();
        boxes.record(None, waiting);
        let mut layers = Vec::new();
        boxes.place(&mut layers, &|_, _| true);
        assert_eq!(layers.len(), MOST_SPINNERS);
    }

    #[test]
    fn an_image_that_will_not_come_is_never_waited_for() {
        let device = RenderDevice::new().expect("a render device");
        device.mark_image_failed(7);
        let mut noted = Vec::new();
        device
            .draw_pixels(32, 96, |context| {
                assert!(!waits_for(context, 7, rect(0.0)), "the failed image");
                assert!(waits_for(context, 8, rect(40.0)), "an image on its way");
                noted = context.take_loading();
                Ok(())
            })
            .expect("drawn");
        assert_eq!(noted, [(8, rect(40.0))]);
    }
}
