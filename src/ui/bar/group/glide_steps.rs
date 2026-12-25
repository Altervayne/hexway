//! The centred group's glide on a bar with glass. Glass is placed by hand,
//! so nothing of the group may be left to the compositor: each frame draws
//! the group part of the way in the base, and the glass is cut to the plate
//! that frame drew. The ends of an island or a plate and every button slide
//! as they do on their layers; a button that arrives shows once the plate has
//! grown under it, and one that leaves goes at once.

// -- Std Imports --
use std::time::{Duration, Instant};

// -- Crate Imports --
use super::glide_parts::{GLIDE, holds_group, parts_group};
use crate::render::LogicalRect;
use crate::ui::bar::Bar;
use crate::ui::bar::layout::{BarLayout, PlacedElement};
use crate::ui::bar::spec::ModuleKind;

/// A glide drawn a step at a time.
#[derive(Debug, Default)]
pub(super) struct GlideSteps {
    /// The layout it left, and when.
    from: Option<(BarLayout, Instant)>,
    /// The layout the last frame drew.
    drawn: Option<BarLayout>,
}

impl GlideSteps {
    /// Glide away from `from`, or from where a glide under way has come.
    pub(super) fn begin(&mut self, from: BarLayout, now: Instant) {
        self.from = Some((self.drawn.take().unwrap_or(from), now));
    }

    pub(super) fn clear(&mut self) {
        *self = GlideSteps::default();
    }

    pub(super) fn started(&self) -> Option<Instant> {
        self.from.as_ref().map(|(_, started)| *started)
    }
}

impl Bar {
    /// The group part of the way to where it lands, as the last frame drew
    /// it.
    pub(in crate::ui::bar) fn stepped(&self) -> Option<&BarLayout> {
        self.group.glide.steps.drawn.as_ref()
    }

    /// Whether a glide on glass has further to go than it was drawn.
    pub fn steps_run(&self) -> bool {
        self.group.glide.steps.from.is_some()
    }

    /// Take the glide on glass to `now`, `layout` being where it lands.
    pub(in crate::ui::bar) fn step_glide(&mut self, layout: &BarLayout, now: Instant) {
        let length = self.group.glide.length.get();
        let steps = &mut self.group.glide.steps;
        let Some((from, started)) = steps.from.as_ref() else {
            return;
        };
        match share_gone(now.saturating_duration_since(*started), length) {
            Some(gone) if self.glass.is_some() => steps.drawn = Some(between(from, layout, gone)),
            _ => steps.clear(),
        }
    }
}

/// How much of a glide of `length` is behind it after `elapsed`; `None` once
/// all of it is.
fn share_gone(elapsed: Duration, length: Duration) -> Option<f32> {
    (elapsed < length).then(|| GLIDE.easing.progress(elapsed.as_secs_f32() / length.as_secs_f32()))
}

fn is_member(element: &PlacedElement) -> bool {
    matches!(element.kind, ModuleKind::StartButton | ModuleKind::WindowList)
}

fn mixed(from: f32, to: f32, gone: f32) -> f32 {
    from + (to - from) * gone
}

/// `rect` with its two ends `gone` of the way there from those of `was`.
fn slid(was: LogicalRect, rect: LogicalRect, gone: f32) -> LogicalRect {
    LogicalRect { left: mixed(was.left, rect.left, gone), right: mixed(was.right, rect.right, gone), ..rect }
}

/// `to` with its group `gone` of the way there from where `from` had it.
fn between(from: &BarLayout, to: &BarLayout, gone: f32) -> BarLayout {
    let mut shown = to.clone();
    let held = |layout: &BarLayout| -> Vec<usize> { (0..layout.containers.len()).filter(|index| holds_group(layout, *index)).collect() };
    let (old, new) = (held(from), held(to));
    // Start's island leads, and the others pair from the end, where the
    // windows' is.
    let partner = |place: usize| match place {
        0 => old.first(),
        _ => (old.len() + place).checked_sub(new.len()).filter(|index| *index > 0).and_then(|index| old.get(index)),
    };
    for (place, index) in new.iter().enumerate() {
        if let Some(was) = partner(place) {
            shown.containers[*index].bounds = slid(from.containers[*was].bounds, to.containers[*index].bounds, gone);
        }
    }
    let was = |element: &PlacedElement| from.elements.iter().find(|was| was.path == element.path).map(|was| was.visual);
    shown.elements.retain_mut(|element| {
        if !is_member(element) {
            return true;
        }
        let plate = shown.containers[element.container].bounds;
        match was(element) {
            Some(was) => {
                element.visual = slid(was, element.visual, gone);
                true
            }
            None => element.visual.left >= plate.left - 1.0 && element.visual.right <= plate.right + 1.0,
        }
    });
    let old_lines: Vec<f32> = from.separators.iter().filter(|line| parts_group(from, line)).map(|line| line.center.x).collect();
    let mut place = 0;
    for line in &mut shown.separators {
        if parts_group(to, line) {
            if let Some(was) = old_lines.get(place) {
                line.center.x = mixed(*was, line.center.x, gone);
            }
            place += 1;
        }
    }
    shown
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::share_gone;
    use crate::config::BarStyle;
    use crate::locale::Catalog;
    use crate::render::theme::{AccentChoice, AccentPreset, GlassMaterial, Ground, glass_bar};
    use crate::render::{GlassPlate, MotionScale, RenderDevice};
    use crate::ui::bar::Bar;
    use crate::ui::bar::dock::lay_tests::dock_spec;
    use crate::ui::bar::window_list_pointer_tests::{slot, view};
    use crate::config::WindowButtons;
    use std::rc::Rc;
    use std::time::Duration;

    fn frame(device: &RenderDevice, bar: &mut Bar) -> GlassPlate {
        let palette = bar.glass.as_ref().expect("glass").dock;
        device.draw_pixels_sized(1366, 128, |context| bar.draw(context, &palette)).expect("a frame");
        let plates = bar.glass_plates();
        let [plate] = plates[..] else { panic!("one plate, not {plates:?}") };
        plate
    }

    fn apps(bar: &mut Bar, count: u64) {
        bar.set_window_list(view((1..=count).map(|key| slot(key, "App")).collect(), WindowButtons::Icons));
    }

    #[test]
    fn a_dock_s_plate_grows_step_by_step_on_glass_and_the_glass_with_it() {
        let device = RenderDevice::new().expect("a render device");
        let mut bar = Bar::new(dock_spec(BarStyle::Premium), Catalog::english());
        bar.follow_motion(MotionScale::Full);
        bar.set_glass(Some(Rc::new(glass_bar(GlassMaterial::Smoked, Ground::Dark, AccentChoice::Preset(AccentPreset::Corridor)))));
        apps(&mut bar, 3);
        let small = frame(&device, &mut bar).bounds;
        apps(&mut bar, 6);
        let mut widths = Vec::new();
        for _ in 0..400 {
            widths.push(frame(&device, &mut bar).bounds.width());
            if !bar.steps_run() {
                break;
            }
            std::thread::sleep(Duration::from_millis(3));
        }
        let large = frame(&device, &mut bar).bounds;
        assert!(large.width() > small.width() + 100.0);
        assert!(widths.windows(2).all(|pair| pair[1] >= pair[0]), "only ever wider: {widths:?}");
        assert!(widths[0] < large.width(), "it does not land at once: {widths:?}");
        assert!(!bar.glides() && bar.stepped().is_none() && bar.glide_layers(std::time::Instant::now()).is_empty(), "at rest, no layer and no frame to come");
    }

    #[test]
    fn a_glide_is_over_at_its_length_and_never_runs_without_motion() {
        let length = Duration::from_millis(150);
        assert_eq!(share_gone(length, length), None);
        assert_eq!(share_gone(Duration::ZERO, Duration::ZERO), None);
        let half = share_gone(length / 2, length).expect("under way");
        assert!(half > 0.5 && half < 1.0, "it slows into place: {half}");
    }
}
