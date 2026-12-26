//! A reorder drag's layers: each button sliding to its new place, 150 ms,
//! and the dragged button riding under the pointer above them. Each is a
//! button painted on its own layer; the base leaves their places empty.

// -- Crate Imports --
use super::Bar;
use super::button_drag::SLIDE_KEYS;
use super::layout::PlacedElement;
use super::spec::{BarLook, ModuleKind};
use super::window_list::{ButtonContent, SlotBadge, WindowSlot, draw_window_button};
use crate::render::theme::Palette;
use crate::render::{
    Easing, Error as RenderError, LayerKey, LayerMotion, LayerSpec, LogicalPoint, RenderContext,
    Timing,
};
use crate::ui::widget::WidgetState;

/// The ridden button's layer, and the first of the sliding buttons'.
const RIDDEN_KEY: LayerKey = LayerKey(40);
const SLIDE_KEY_BASE: u32 = 41;
const SLIDE: Timing = Timing::new(150, Easing::Decelerate);

impl Bar {
    /// The drag's layers: the buttons sliding, then the ridden one on top.
    pub(super) fn drag_layers(&mut self) -> Vec<LayerSpec> {
        if !self.drag.lifted {
            return Vec::new();
        }
        let mut layers = Vec::new();
        for (index, slide) in self.drag.slides.iter_mut().enumerate() {
            let key = LayerKey(SLIDE_KEY_BASE + index as u32);
            let spec = LayerSpec::painted(key, slide.to, slide.started);
            let motion = if std::mem::replace(&mut slide.started, false) {
                LayerMotion::From {
                    opacity: 1.0,
                    offset: LogicalPoint {
                        x: slide.from.left - slide.to.left,
                        y: slide.from.top - slide.to.top,
                    },
                    timing: SLIDE,
                }
            } else {
                LayerMotion::None
            };
            layers.push(spec.with_motion(motion));
        }
        let elements = self.slot_elements();
        if let Some(rect) = self.ridden_rect(&elements) {
            let dirty = !std::mem::replace(&mut self.drag.ridden_painted, true);
            layers.push(LayerSpec::painted(RIDDEN_KEY, rect, dirty));
        }
        layers
    }

    /// Paint a drag layer, when `key` names one. Returns whether it did.
    pub(super) fn paint_drag_layer(
        &self,
        key: LayerKey,
        context: &mut RenderContext<'_>,
        palette: &Palette,
    ) -> Result<bool, RenderError> {
        let (slot_key, rect) = if key == RIDDEN_KEY {
            let Some((pressed, _)) = self.drag.pressed else {
                return Ok(false);
            };
            match self.ridden_rect(&self.slot_elements()) {
                Some(rect) => (pressed, rect),
                None => return Ok(false),
            }
        } else if (SLIDE_KEY_BASE..SLIDE_KEY_BASE + SLIDE_KEYS).contains(&key.0) {
            match self.drag.slides.get((key.0 - SLIDE_KEY_BASE) as usize) {
                Some(slide) => (slide.key, slide.to),
                None => return Ok(false),
            }
        } else {
            return Ok(false);
        };
        let Some(slot) = self.window_list.slot(slot_key) else {
            return Ok(true);
        };
        // An icon lifted off the dock leaves its marks behind.
        let lifted = key == RIDDEN_KEY && self.spec.is_dock();
        let bare = lifted.then(|| WindowSlot {
            windows: 0,
            starting: false,
            attention: false,
            badge: SlotBadge::default(),
            ..slot.clone()
        });
        let slot = bare.as_ref().unwrap_or(slot);
        let Some(template) = self.slot_elements().into_iter().next() else {
            return Ok(true);
        };
        let element = PlacedElement {
            visual: rect,
            hit: None,
            kind: ModuleKind::WindowList,
            ..template
        };
        let container = self.layout.containers[element.container].kind;
        let look = BarLook {
            palette,
            spec: &self.spec,
            catalog: self.catalog,
            floating: self.floating,
            attention: self.status.attention,
            badges: self.badge_look(),
            glass: self.glass.as_deref(),
            ground_lent: self.ground_lent,
        };
        let content = ButtonContent::Slot {
            slot,
            labelled: self.layout.list_labelled,
        };
        let state = WidgetState {
            pressed: key == RIDDEN_KEY && !lifted,
            ..WidgetState::default()
        };
        draw_window_button(context, &element, container, &look, content, state)?;
        Ok(true)
    }
}
