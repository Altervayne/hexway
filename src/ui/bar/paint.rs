//! The bar's frame: lay out for the bar's current size, then draw shadows,
//! containers, the console mark's glow, separators, the docked Show desktop
//! sliver's rule, plates, each element's
//! content clipped to its rect, and the console's open ticks. The layout drawn
//! is kept as the hit-test cache. When the islands are layers of their own,
//! the base draws nothing and each island's layer draws its part.

// -- Crate Imports --
use super::layout::{BarLayout, LayoutModule, PlacedElement, TrayFit, Zone, lay_out_zones};
use super::spec::Orientation;
use super::spec::{BarLook, ModuleKind, WidgetFrame};
use super::window_list::{ButtonContent, OVERFLOW_KEY, WindowListInput, draw_window_button};
use super::{Bar, containers, plates, zone_index};
use crate::config::BarModule;
use crate::render::theme::Palette;
use crate::render::{Error as RenderError, LogicalPoint, RenderContext, Shadow};
use crate::ui::glyphs::mark_hexagon;
use crate::ui::widget::WidgetState;
use crate::ui::widgets::mark_center;

impl Bar {
    pub(super) fn modules_for(&self, zone: Zone) -> Vec<LayoutModule> {
        let mut modules: Vec<LayoutModule> = self.zones[zone_index(zone)]
            .iter()
            .filter(|(kind, _)| *kind != ModuleKind::Media || self.media_present())
            .map(|(kind, widget)| LayoutModule {
                kind: *kind,
                interactive: widget.is_interactive(),
            })
            .collect();
        // The window list is many elements, not one widget: it is laid out
        // after the fixed modules, in the run they leave. Hives ride at its
        // head, so it is there for either.
        let listed = self.spec.shows(BarModule::Windows) || self.spec.shows(BarModule::Hives);
        if zone == Zone::Start && listed {
            modules.push(LayoutModule {
                kind: ModuleKind::WindowList,
                interactive: true,
            });
        }
        modules
    }

    pub(super) fn window_list_input(&self) -> WindowListInput {
        let view = self.window_list.shown();
        WindowListInput {
            keys: self.shown_order(view.slots.iter().map(|slot| slot.key).collect()),
            children: view
                .slots
                .iter()
                .map(|slot| slot.children.iter().map(|child| child.key).collect())
                .collect(),
            mode: Some(view.fit_mode(self.spec.orientation() == Orientation::Horizontal)),
            hives: view
                .slots
                .iter()
                .take_while(|slot| slot.hive.is_some())
                .count(),
        }
    }

    fn state_for(&self, element: &PlacedElement) -> WidgetState {
        WidgetState {
            hovered: self.interaction.hovered == Some(element.path),
            pressed: self.interaction.pressed == Some(element.path),
            open: (self.start_open && element.kind == ModuleKind::StartButton)
                || (self.calendar_open() && element.kind == ModuleKind::Clock)
                || self.status_panel_open(element.kind),
        }
    }

    /// Lay out one frame and draw it, unless the islands are layers of
    /// their own. The layout becomes the hit-test cache.
    pub fn draw(
        &mut self,
        context: &mut RenderContext<'_>,
        palette: &Palette,
    ) -> Result<(), RenderError> {
        let bar_size = context.bar_size();
        let zones = [Zone::Start, Zone::Center, Zone::End].map(|zone| self.modules_for(zone));
        let tray = {
            let shown = self.status.tray.borrow();
            TrayFit { icons: shown.on_bar.len(), hidden: !shown.hidden.is_empty() }
        };
        let layout = lay_out_zones(
            &self.spec,
            bar_size,
            [&zones[0], &zones[1], &zones[2]],
            &self.window_list_input(),
            tray,
        );
        if !self.islands_layered() {
            self.paint_layout(context, palette, &layout)?;
        }
        self.layout = layout;
        self.bar_size = bar_size;
        Ok(())
    }

    /// Draw `layout`: shadows, containers, the console mark's glow,
    /// separators, plates, each element's content clipped to its rect, then
    /// the console's open ticks.
    pub(super) fn paint_layout(
        &self,
        context: &mut RenderContext<'_>,
        palette: &Palette,
        layout: &BarLayout,
    ) -> Result<(), RenderError> {
        let look = BarLook {
            palette,
            spec: &self.spec,
            catalog: self.catalog,
            floating: self.floating,
            attention: self.status.attention,
        };
        if self.spec.is_islands() {
            containers::draw_elevation(context, layout, &look)?;
        }
        containers::draw_containers(context, layout, &look)?;
        if self.status.mark.get().glows(self.spec.is_console(), self.start_picture.borrow().is_some()) {
            self.draw_mark_glow(context, layout, palette)?;
        }
        containers::draw_separators(context, layout, palette)?;
        if let Some(sliver) = layout.show_desktop.filter(|_| !self.spec.is_islands()) {
            containers::draw_sliver_rule(context, sliver, self.spec.orientation(), palette)?;
        }
        for element in &layout.elements {
            if matches!(element.kind, ModuleKind::WindowList | ModuleKind::Media) {
                continue;
            }
            let container = layout.containers[element.container].kind;
            plates::draw_plates(context, element, container, self.state_for(element), &look)?;
        }
        for element in &layout.elements {
            if element.kind == ModuleKind::WindowList {
                self.draw_window_element(context, element, layout, &look)?;
                continue;
            }
            let Some(widget) = self.widget_at(element.path) else {
                continue;
            };
            let frame = WidgetFrame {
                bounds: element.visual,
                state: self.state_for(element),
                compact: element.compact,
                media_fit: layout.media_fit,
                look: &look,
            };
            context.with_clip(element.visual, |context| widget.draw(context, &frame))?;
        }
        self.draw_progress_line(context, layout, palette)?;
        self.draw_outer_marks(context, layout, &look)?;
        self.draw_merge_ring(context, layout, palette)?;
        if self.spec.is_console() {
            for element in &layout.elements {
                if self.state_for(element).open {
                    plates::draw_open_ticks(context, element.visual, palette)?;
                }
            }
        }
        Ok(())
    }

    /// One window button: a slot, its placeholder, or the overflow tile.
    fn draw_window_element(
        &self,
        context: &mut RenderContext<'_>,
        element: &PlacedElement,
        layout: &BarLayout,
        look: &BarLook<'_>,
    ) -> Result<(), RenderError> {
        let key = element.path.item;
        if self.drag_hides(key) {
            return Ok(());
        }
        let content = if key == OVERFLOW_KEY {
            let shown: Vec<u64> = layout
                .elements
                .iter()
                .filter(|placed| placed.kind == ModuleKind::WindowList)
                .map(|placed| placed.path.item)
                .collect();
            let hidden = self
                .window_list
                .shown()
                .slots
                .iter()
                .filter(|slot| !shown.contains(&slot.key));
            let (count, attention) = hidden.fold((0, false), |(count, attention), slot| {
                (count + 1, attention || slot.attention)
            });
            ButtonContent::Overflow { count, attention }
        } else if self.window_list.is_placeholder(key) {
            ButtonContent::Placeholder
        } else if let Some((_, child)) = self.window_list.child(key) {
            ButtonContent::Child(child)
        } else {
            match self.window_list.slot(key) {
                Some(slot) => ButtonContent::Slot {
                    slot,
                    labelled: layout.list_labelled,
                },
                None => ButtonContent::Placeholder,
            }
        };
        let container = layout.containers[element.container].kind;
        let state = self.state_for(element);
        context.with_clip(element.visual, |context| {
            draw_window_button(context, element, container, look, content, state)
        })
    }

    /// The console mark's accent glow, behind the mark.
    fn draw_mark_glow(
        &self,
        context: &mut RenderContext<'_>,
        layout: &BarLayout,
        palette: &Palette,
    ) -> Result<(), RenderError> {
        let marks: Vec<_> = layout
            .elements
            .iter()
            .filter(|element| element.kind == ModuleKind::StartButton)
            .map(|element| {
                mark_hexagon(mark_center(
                    element.visual,
                    element.compact,
                    self.spec.is_islands(),
                ))
            })
            .collect();
        for blur in [6.0, 3.0] {
            context.draw_shadow(
                &marks,
                Shadow {
                    offset: LogicalPoint { x: 0.0, y: 0.0 },
                    blur,
                    color: palette.accent_glow,
                },
            )?;
        }
        Ok(())
    }
}
