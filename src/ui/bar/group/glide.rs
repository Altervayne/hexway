//! The centred group's glide: when the group lands somewhere new, its parts
//! slide 150 ms from where they stood to where they land, decelerating as the
//! active line does, each on a painted layer of its own above the bar's base,
//! which leaves their places empty meanwhile and still casts the islands'
//! shadows. A button that leaves draws as it was. With reduced motion (fades
//! only) or motion off it lands at once, and so does a bar whose islands show
//! one by one, whose buttons are being dragged, or whose icons are grown under
//! the pointer. Hit-testing always reads
//! the landed layout, never a frame of the glide.

// -- Std Imports --
use std::cell::Cell;
use std::time::{Duration, Instant};

// -- Crate Imports --
use super::glide_steps::GlideSteps;
use super::glide_parts::{GLIDE, GlidePart, PartContent, glide_parts, holds_group, parts_group};
use crate::render::theme::Palette;
use crate::render::{Error as RenderError, LayerKey, LayerMotion, LayerSpec, LogicalSize, MotionScale, RenderContext};
use crate::ui::bar::Bar;
use crate::ui::bar::containers::{draw_containers, draw_separators};
use crate::ui::bar::layout::BarLayout;
use crate::ui::bar::plates::draw_plates;
use crate::ui::bar::spec::{BarSpec, ModuleKind};
use crate::ui::bar::window_list::{ButtonContent, WindowSlot, draw_window_button};
use crate::ui::widget::WidgetState;

/// A glide under way, and what it needs to draw.
#[derive(Debug, Default)]
pub(super) struct GroupGlide {
    /// How long a glide runs under the motion the bar plays with.
    pub(super) length: Cell<Duration>,
    /// The buttons as they were before the last landing: one that leaves
    /// draws from here.
    leaving: Vec<WindowSlot>,
    /// Each part, and whether its layer is still to start.
    parts: Vec<(GlidePart, bool)>,
    started: Option<Instant>,
    /// The last frame of a centred bar: its spec, its size and its layout,
    /// which a relayout for the media coming or going does not forget.
    last: Option<(BarSpec, LogicalSize, BarLayout)>,
    /// The glide of a bar on glass, drawn in the base a step at a time.
    pub(super) steps: GlideSteps,
}

impl Bar {
    /// Follow the motion the bar plays with: no glide unless things move.
    pub(in crate::ui::bar) fn follow_glide_motion(&self, motion: MotionScale) {
        let length = if motion.travels() { motion.apply(GLIDE).duration } else { Duration::ZERO };
        self.group.glide.length.set(length);
    }

    /// Keep the buttons as they show before a change lands.
    pub(super) fn keep_leaving_slots(&mut self) {
        self.group.glide.leaving = self.window_list.shown().slots.clone();
    }

    fn gliding(&self, now: Instant) -> bool {
        let length = self.group.glide.length.get();
        self.group.glide.started.is_some_and(|started| now < started + length)
    }

    /// Start the group gliding from the last frame's layout to `layout`,
    /// when it moved on the same bar at the same size.
    pub(in crate::ui::bar) fn begin_glide(&mut self, layout: &BarLayout, bar_size: LogicalSize, now: Instant) {
        if !self.gliding(now) {
            self.group.glide.parts.clear();
            self.group.glide.started = None;
        }
        let last = std::mem::take(&mut self.group.glide.last);
        let same_bar = last.as_ref().is_some_and(|(spec, size, _)| *spec == self.spec && *size == bar_size);
        if !same_bar || !self.spec.is_centred() {
            // A glide under way belongs to a look or a size that is gone.
            self.group.glide.parts.clear();
            self.group.glide.started = None;
            self.group.glide.steps.clear();
        }
        if !self.spec.is_centred() {
            return;
        }
        self.group.glide.last = Some((self.spec, bar_size, layout.clone()));
        let Some((_, _, from)) = last.filter(|_| same_bar) else {
            return;
        };
        if self.group.glide.length.get().is_zero() || self.islands_layered() || self.drag.lifted || self.magnifier.is_grown() {
            return;
        }
        if let Some(parts) = glide_parts(&from, layout, bar_size) {
            if self.glass.is_some() {
                self.group.glide.steps.begin(from, now);
                return;
            }
            self.group.glide.parts = parts.into_iter().map(|part| (part, true)).collect();
            self.group.glide.started = Some(now);
        }
    }

    /// Leave the group where it stands: the next frame glides from nothing.
    pub(in crate::ui::bar) fn land_group(&mut self) {
        let glide = &mut self.group.glide;
        (glide.last, glide.started) = (None, None);
        glide.parts.clear();
        glide.steps.clear();
    }

    /// The base to draw while the group glides: `layout` without the group's
    /// parts, which their layers draw; `None` at rest.
    pub(in crate::ui::bar) fn glide_base(&self, layout: &BarLayout) -> Option<BarLayout> {
        if self.group.glide.parts.is_empty() {
            return None;
        }
        let kept: Vec<usize> = (0..layout.containers.len()).filter(|index| !holds_group(layout, *index)).collect();
        let member = |kind| matches!(kind, ModuleKind::StartButton | ModuleKind::WindowList);
        Some(BarLayout {
            containers: kept.iter().map(|index| layout.containers[*index]).collect(),
            separators: layout.separators.iter().filter(|separator| !parts_group(layout, separator)).copied().collect(),
            elements: layout
                .elements
                .iter()
                .filter(|element| !member(element.kind))
                .map(|element| {
                    let mut element = *element;
                    element.container = kept.iter().position(|index| *index == element.container).unwrap_or(0);
                    element
                })
                .collect(),
            group: None,
            ..layout.clone()
        })
    }

    /// The glide's layers for this frame, each set off once.
    pub(in crate::ui::bar) fn glide_layers(&mut self, now: Instant) -> Vec<LayerSpec> {
        if !self.gliding(now) {
            return Vec::new();
        }
        let mut layers = Vec::new();
        for (part, fresh) in &mut self.group.glide.parts {
            let motion = if std::mem::replace(fresh, false) { part.motion } else { LayerMotion::None };
            let painted = LayerSpec::painted(part.key, part.bounds, motion != LayerMotion::None);
            layers.push(painted.with_opacity(part.opacity).with_motion(motion));
        }
        layers
    }

    /// How long until the glide under way ends, so the bar draws again then
    /// and its parts rest in the base.
    pub(in crate::ui::bar) fn glide_left(&self, now: Instant) -> Option<Duration> {
        let started = self.group.glide.started.or(self.group.glide.steps.started())?;
        Some((started + self.group.glide.length.get()).saturating_duration_since(now))
    }

    /// Whether the last frame left the group to its glide's layers.
    pub(in crate::ui::bar) fn glides(&self) -> bool {
        !self.group.glide.parts.is_empty() || self.steps_run()
    }

    /// Paint the glide layer `key`, if it is one. Returns whether it was.
    pub(in crate::ui::bar) fn paint_glide_layer(
        &self,
        key: LayerKey,
        context: &mut RenderContext<'_>,
        palette: &Palette,
    ) -> Result<bool, RenderError> {
        let Some((part, _)) = self.group.glide.parts.iter().find(|(part, _)| part.key == key) else {
            return Ok(false);
        };
        let look = self.look(palette);
        match part.content {
            PartContent::Container(container) => {
                let layout = BarLayout { containers: vec![container], ..BarLayout::default() };
                draw_containers(context, &layout, &look)?;
            }
            PartContent::Separator(separator) => {
                let layout = BarLayout { separators: vec![separator], ..BarLayout::default() };
                draw_separators(context, &layout, &look)?;
            }
            PartContent::Element(element) => {
                if element.kind != ModuleKind::WindowList {
                    let glows = self.status.logo.get().glows(self.spec.is_console(), self.start_picture.borrow().is_some());
                    if glows && element.kind == ModuleKind::StartButton {
                        let alone = BarLayout { elements: vec![element], ..BarLayout::default() };
                        self.draw_logo_glow(context, &alone, palette)?;
                    }
                    let container = self.layout.containers[element.container].kind;
                    draw_plates(context, &element, container, self.state_for(&element), &look)?;
                }
                self.paint_content(context, &element, &self.layout, &look)?;
            }
            PartContent::Leaving(element, container) => {
                let Some(slot) = self.group.glide.leaving.iter().find(|slot| slot.key == element.path.item) else {
                    return Ok(true);
                };
                let content = ButtonContent::Slot { slot, labelled: self.layout.list_labelled };
                context.with_clip(element.visual, |context| {
                    draw_window_button(context, &element, container, &look, content, WidgetState::default())
                })?;
            }
        }
        Ok(true)
    }
}
