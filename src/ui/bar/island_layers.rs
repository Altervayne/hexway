//! A popped-out islands bar whose islands show one by one, or keep one out:
//! each island is a painted layer of its own and the base draws nothing, so
//! an island arrives sliding in from past the edge and leaves fading out,
//! while the others stay where they are. An island is named by its place
//! among the islands, start to end. A hidden island is never painted; the
//! layers above the islands (the hover veil, the window list's marks) leave
//! with the island they sit on.

// -- Crate Imports --
use super::Bar;
use super::containers::toward_screen_edge;
use super::layout::{BarLayout, ContainerKind, Zone};
use super::spec::{ModuleKind, Orientation};
use crate::render::theme::Palette;
use crate::render::{
    Easing, Error as RenderError, LayerKey, LayerMotion, LayerSpec, LogicalRect, RenderContext,
    Timing,
};

/// Island layers' keys begin here, one per island by its place.
const ISLAND_KEY: u32 = 60;
/// How many islands may have layers: more than any layout makes.
const MOST_ISLANDS: u32 = 16;
/// How an island arrives and leaves.
const ARRIVE: Timing = Timing::new(150, Easing::Decelerate);
const LEAVE: Timing = Timing::new(200, Easing::Accelerate);
/// The room round an island its layer keeps for the island's shadow, and how
/// far past its own thickness an arriving island starts.
const SHADOW_ROOM: f32 = 12.0;
const SLIDE_PAST: f32 = 12.0;

/// Which islands hide, when the islands are layers.
#[derive(Clone, Debug, Default, PartialEq)]
pub(super) struct IslandLayers {
    /// `None` while the islands are drawn in the base.
    hidden: Option<Vec<usize>>,
    /// The islands hidden in the last scene, so the next knows which arrive.
    was_hidden: Vec<usize>,
}

impl Bar {
    /// Draw each island as a layer of its own with those in `hidden` out of
    /// sight, or with `None` every island in the base again. Returns whether
    /// that changes what shows.
    pub fn set_hidden_islands(&mut self, hidden: Option<Vec<usize>>) -> bool {
        let changed = self.island_layers.hidden != hidden;
        if hidden.is_none() {
            self.island_layers.was_hidden.clear();
        }
        self.island_layers.hidden = hidden;
        changed
    }

    /// Whether the islands are layers of their own.
    pub(super) fn islands_layered(&self) -> bool {
        self.island_layers.hidden.is_some()
    }

    /// The islands' container indices, by their place.
    fn island_containers(&self) -> Vec<usize> {
        island_containers(&self.layout)
    }

    /// How many islands the last frame laid out.
    pub fn island_count(&self) -> usize {
        self.island_containers().len()
    }

    /// Where each island runs along the bar, start and end, by its place.
    pub fn island_spans(&self) -> Vec<(f32, f32)> {
        self.island_containers()
            .into_iter()
            .map(|container| self.along_rect(self.layout.containers[container].bounds))
            .collect()
    }

    /// The islands that come out with `island`: the hives' island and the
    /// windows' island go together, so the hives never show on their own, and
    /// on a centred bar the Start island goes with them, as one group.
    pub fn island_partners(&self, island: usize) -> Vec<usize> {
        let containers = self.island_containers();
        let island_of = |hive: bool| {
            self.window_elements()
                .find(|element| {
                    self.window_list
                        .slot(element.path.item)
                        .is_some_and(|slot| slot.hive.is_some() == hive)
                })
                .and_then(|element| containers.iter().position(|container| *container == element.container))
        };
        let start = self.start_island().filter(|_| self.spec.is_centred());
        let mut group: Vec<usize> = [start, island_of(true), island_of(false)].into_iter().flatten().collect();
        group.dedup();
        if group.len() < 2 || !group.contains(&island) {
            return Vec::new();
        }
        group.retain(|other| *other != island);
        group
    }

    /// The island whose stretch of the bar holds `along`.
    pub fn island_at(&self, along: f32) -> Option<usize> {
        self.island_spans()
            .iter()
            .position(|(start, end)| along >= *start && along < *end)
    }

    /// The islands holding the end zone: the clock and system status.
    pub fn status_islands(&self) -> Vec<usize> {
        let containers = self.island_containers();
        let mut status: Vec<usize> = self
            .layout
            .elements
            .iter()
            .filter(|element| element.path.zone == Zone::End)
            .filter_map(|element| containers.iter().position(|c| *c == element.container))
            .collect();
        status.dedup();
        status
    }

    /// The island holding the Start button.
    pub fn start_island(&self) -> Option<usize> {
        let containers = self.island_containers();
        let element = self
            .layout
            .elements
            .iter()
            .find(|element| element.kind == ModuleKind::StartButton)?;
        containers.iter().position(|c| *c == element.container)
    }

    /// The layers of the islands for this frame, bottom to top.
    pub(super) fn island_scene(&mut self) -> Vec<LayerSpec> {
        let Some(hidden) = self.island_layers.hidden.clone() else {
            return Vec::new();
        };
        let thickness = match self.spec.orientation() {
            Orientation::Horizontal => self.bar_size.height,
            Orientation::Vertical => self.bar_size.width,
        };
        let offset = toward_screen_edge(self.spec.edge, thickness + SLIDE_PAST);
        let mut layers = Vec::new();
        for (place, container) in self.island_containers().into_iter().enumerate() {
            if place as u32 >= MOST_ISLANDS {
                break;
            }
            let is_hidden = hidden.contains(&place);
            let was_hidden = self.island_layers.was_hidden.contains(&place);
            let motion = match (was_hidden, is_hidden) {
                (true, false) => LayerMotion::From {
                    opacity: 0.0,
                    offset,
                    timing: ARRIVE,
                },
                (false, true) => LayerMotion::Glide(LEAVE),
                _ => LayerMotion::None,
            };
            let bounds = self.island_room(self.layout.containers[container].bounds);
            let key = LayerKey(ISLAND_KEY + place as u32);
            layers.push(
                LayerSpec::painted(key, bounds, !is_hidden)
                    .with_opacity(if is_hidden { 0.0 } else { 1.0 })
                    .with_motion(motion),
            );
        }
        self.island_layers.was_hidden = hidden;
        layers
    }

    /// Paint the island layer `key`, if it is one. Returns whether it was.
    pub(super) fn paint_island_layer(
        &self,
        key: LayerKey,
        context: &mut RenderContext<'_>,
        palette: &Palette,
    ) -> Result<bool, RenderError> {
        let Some(place) = key
            .0
            .checked_sub(ISLAND_KEY)
            .filter(|place| *place < MOST_ISLANDS)
        else {
            return Ok(false);
        };
        let Some(container) = self.island_containers().get(place as usize).copied() else {
            return Ok(true);
        };
        let part = island_part(&self.layout, container);
        self.paint_layout(context, palette, &part)?;
        Ok(true)
    }

    /// Whether a layer resting on `bounds` sits on a hidden island.
    pub(super) fn on_hidden_island(&self, bounds: LogicalRect) -> bool {
        let Some(hidden) = self.island_layers.hidden.as_ref() else {
            return false;
        };
        let x = (bounds.left + bounds.right) / 2.0;
        let y = (bounds.top + bounds.bottom) / 2.0;
        self.island_containers()
            .into_iter()
            .enumerate()
            .filter(|(place, _)| hidden.contains(place))
            .any(|(_, container)| {
                let island = self.layout.containers[container].bounds;
                x >= island.left && x < island.right && y >= island.top && y < island.bottom
            })
    }

    /// An island's rect with room for its shadow, inside the bar.
    fn island_room(&self, island: LogicalRect) -> LogicalRect {
        LogicalRect {
            left: (island.left - SHADOW_ROOM).max(0.0),
            top: (island.top - SHADOW_ROOM).max(0.0),
            right: (island.right + SHADOW_ROOM).min(self.bar_size.width),
            bottom: (island.bottom + SHADOW_ROOM).min(self.bar_size.height),
        }
    }

    /// Where `rect` runs along the bar.
    fn along_rect(&self, rect: LogicalRect) -> (f32, f32) {
        match self.spec.orientation() {
            Orientation::Horizontal => (rect.left, rect.right),
            Orientation::Vertical => (rect.top, rect.bottom),
        }
    }
}

/// The islands' container indices in `layout`, by their place.
fn island_containers(layout: &BarLayout) -> Vec<usize> {
    layout
        .containers
        .iter()
        .enumerate()
        .filter(|(_, container)| matches!(container.kind, ContainerKind::Island { .. }))
        .map(|(index, _)| index)
        .collect()
}

/// The part of `layout` that is the island `container`: it alone, with the
/// elements and separators on it.
fn island_part(layout: &BarLayout, container: usize) -> BarLayout {
    let island = layout.containers[container];
    let bounds = island.bounds;
    let inside = |x: f32, y: f32| {
        x >= bounds.left && x <= bounds.right && y >= bounds.top && y <= bounds.bottom
    };
    BarLayout {
        media_fit: layout.media_fit,
        tray_fold: layout.tray_fold,
        progress_line: layout.progress_line.filter(|line| inside(line.left, line.top)),
        containers: vec![island],
        separators: layout
            .separators
            .iter()
            .filter(|separator| inside(separator.center.x, separator.center.y))
            .copied()
            .collect(),
        elements: layout
            .elements
            .iter()
            .filter(|element| element.container == container)
            .copied()
            .map(|mut element| {
                element.container = 0;
                element
            })
            .collect(),
        list_labelled: layout.list_labelled,
        show_desktop: None,
        group: None,
    }
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::{island_containers, island_part};
    use crate::config::{BarForm, BarStyle, BarWidth, DockEdge};
    use crate::render::{LayerMotion, LogicalRect};
    use crate::ui::bar::Bar;
    use crate::ui::bar::layout::{BarLayout, Container, ContainerKind, IslandShape};
    use crate::ui::bar::layout_tests::{bar_size, lay_out_default, spec};

    /// A premium islands bar at the bottom: the Start island and the status
    /// island.
    fn islands_bar() -> Bar {
        let spec = spec(
            DockEdge::Bottom,
            BarForm::Islands,
            BarStyle::Premium,
            48.0,
            BarWidth::Slim,
        );
        let size = bar_size(&spec, 1920.0, 1080.0);
        let mut bar = Bar::new(spec, crate::locale::Catalog::english());
        bar.layout = lay_out_default(&spec, size);
        bar.bar_size = size;
        bar
    }

    #[test]
    fn an_island_is_found_within_its_own_stretch_and_the_status_island_ends_the_bar() {
        let bar = islands_bar();
        let spans = bar.island_spans();
        assert_eq!(spans.len(), 2);
        let (start, end) = spans[0];
        assert_eq!(bar.island_at(start), Some(0));
        assert_eq!(bar.island_at((start + end) / 2.0), Some(0));
        assert_ne!(bar.island_at(end), Some(0), "its end is past it");
        assert_eq!(bar.island_at(end + 1.0), None, "between islands");
        assert_eq!(bar.start_island(), Some(0));
        assert_eq!(bar.status_islands(), [1]);
    }

    #[test]
    fn hidden_islands_change_once_and_arrive_from_past_the_edge() {
        let mut bar = islands_bar();
        assert!(bar.set_hidden_islands(Some(vec![0])));
        assert!(!bar.set_hidden_islands(Some(vec![0])), "the same again");
        let scene = bar.island_scene();
        assert_eq!(scene.len(), 2);
        assert_eq!((scene[0].opacity, scene[1].opacity), (0.0, 1.0));
        assert!(
            !scene[0].dirty && scene[1].dirty,
            "a hidden island is never painted"
        );
        assert!(bar.set_hidden_islands(Some(Vec::new())));
        let scene = bar.island_scene();
        assert!(matches!(scene[0].motion, LayerMotion::From { offset, .. } if offset.y > 48.0));
        assert_eq!(scene[1].motion, LayerMotion::None);
        assert!(bar.set_hidden_islands(Some(vec![0, 1])));
        let scene = bar.island_scene();
        assert!(
            scene
                .iter()
                .all(|layer| matches!(layer.motion, LayerMotion::Glide(_)))
        );
        assert!(bar.set_hidden_islands(None));
        assert!(bar.island_scene().is_empty(), "back in the base");
    }

    fn island(left: f32, right: f32) -> Container {
        Container {
            kind: ContainerKind::Island {
                shape: IslandShape::Round,
                textured: false,
            },
            bounds: LogicalRect {
                left,
                top: 4.0,
                right,
                bottom: 44.0,
            },
        }
    }

    #[test]
    fn an_island_part_holds_that_island_alone() {
        let layout = BarLayout {
            containers: vec![island(8.0, 56.0), island(1700.0, 1900.0)],
            ..BarLayout::default()
        };
        assert_eq!(island_containers(&layout), [0, 1]);
        let part = island_part(&layout, 1);
        assert_eq!(part.containers.len(), 1);
        assert_eq!(part.containers[0].bounds.left, 1700.0);
        assert!(part.elements.is_empty() && part.separators.is_empty());
    }
}
