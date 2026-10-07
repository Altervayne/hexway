//! The bar's frame: lay out for the bar's current size, then draw shadows,
//! containers, the console mark's glow, separators, plates, each element's
//! content clipped to its rect, and the console's open ticks. The layout drawn
//! is kept as the hit-test cache.

// -- Crate Imports --
use super::layout::{BarLayout, LayoutModule, PlacedElement, Zone, lay_out};
use super::spec::{BarLook, ModuleKind, WidgetFrame};
use super::{Bar, containers, plates, zone_index};
use crate::render::theme::Palette;
use crate::render::{Error as RenderError, LogicalPoint, RenderContext, Shadow};
use crate::ui::glyphs::mark_hexagon;
use crate::ui::widget::WidgetState;
use crate::ui::widgets::mark_center;

impl Bar {
    fn modules_for(&self, zone: Zone) -> Vec<LayoutModule> {
        self.zones[zone_index(zone)]
            .iter()
            .map(|(kind, widget)| LayoutModule {
                kind: *kind,
                interactive: widget.is_interactive(),
            })
            .collect()
    }

    fn state_for(&self, element: &PlacedElement) -> WidgetState {
        WidgetState {
            hovered: self.interaction.hovered == Some(element.path),
            pressed: self.interaction.pressed == Some(element.path),
            open: self.start_open && element.kind == ModuleKind::StartButton,
        }
    }

    /// Draw one frame: shadows, containers, the console mark's glow,
    /// separators, plates, each element's content clipped to its rect, then
    /// the console's open ticks. The layout drawn becomes the hit-test cache.
    pub fn draw(
        &mut self,
        context: &mut RenderContext<'_>,
        palette: &Palette,
    ) -> Result<(), RenderError> {
        let bar_size = context.bar_size();
        let layout = lay_out(
            &self.spec,
            bar_size,
            &self.modules_for(Zone::Start),
            &self.modules_for(Zone::End),
        );
        let look = BarLook {
            palette,
            spec: &self.spec,
        };
        if self.spec.is_islands() {
            containers::draw_elevation(context, &layout, &look)?;
        }
        containers::draw_containers(context, &layout, &look)?;
        if self.spec.is_console() {
            self.draw_mark_glow(context, &layout, palette)?;
        }
        containers::draw_separators(context, &layout, palette)?;
        for element in &layout.elements {
            let container = layout.containers[element.container].kind;
            plates::draw_plates(context, element, container, self.state_for(element), &look)?;
        }
        for element in &layout.elements {
            let Some(widget) = self.widget_at(element.path) else {
                continue;
            };
            let frame = WidgetFrame {
                bounds: element.visual,
                state: self.state_for(element),
                compact: element.compact,
                look: &look,
            };
            context.with_clip(element.visual, |context| widget.draw(context, &frame))?;
        }
        if self.spec.is_console() {
            for element in &layout.elements {
                if self.state_for(element).open {
                    plates::draw_open_ticks(context, element.visual, palette)?;
                }
            }
        }
        self.layout = layout;
        self.bar_size = bar_size;
        Ok(())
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
