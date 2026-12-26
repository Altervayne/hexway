//! The bar's frame: lay out for the bar's current size, then draw shadows,
//! containers, the console logo's glow, separators, the docked Show desktop
//! sliver in its tone, plates, each element's
//! content clipped to its rect, and the console's open ticks. The layout drawn
//! is kept as the hit-test cache. When the islands are layers of their own,
//! the base draws nothing and each island's layer draws its part.

// -- Crate Imports --
use super::dock::{DockSlot, draw_dock_shadows, draw_dock_start};
use super::layout::{BarLayout, LayoutModule, PlacedElement, TrayFit, Zone, lay_out_zones};
use super::on_glass::stands_on_plate;
use super::sliver::{SliverTone, draw_sliver};
use super::spec::Orientation;
use super::spec::{BarLook, ModuleKind, WidgetFrame};
use super::window_list::{ButtonContent, OVERFLOW_KEY, WindowListInput, draw_window_button};
use super::{Bar, containers, plates, zone_index};
use crate::config::BarModule;
use crate::render::theme::Palette;
use crate::render::{Error as RenderError, RenderContext};
use crate::ui::glyphs::draw_start_logo_glow;
use crate::ui::widget::WidgetState;
use crate::ui::widgets::logo_center;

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
            dock: if self.spec.is_dock() { view.slots.iter().map(DockSlot::of).collect() } else { Vec::new() },
        }
    }

    pub(super) fn state_for(&self, element: &PlacedElement) -> WidgetState {
        WidgetState {
            // An icon that grows needs no plate to say the pointer is on it.
            hovered: self.interaction.hovered == Some(element.path) && !self.growth_shows(),
            pressed: self.interaction.pressed == Some(element.path),
            open: (self.start_open && element.kind == ModuleKind::StartButton)
                || (self.calendar_open() && element.kind == ModuleKind::Clock)
                || self.status_panel_open(element.kind)
                || super::app_entries::part_of(element.kind).is_some_and(|part| self.status.app_menu_open == Some(part)),
        }
    }

    /// Lay out one frame and draw it, unless the islands are layers of
    /// their own. The layout becomes the hit-test cache. While the centred
    /// group glides, the base leaves its parts to their layers.
    pub fn draw(
        &mut self,
        context: &mut RenderContext<'_>,
        palette: &Palette,
    ) -> Result<(), RenderError> {
        let bar_size = context.bar_size();
        self.badges.scale.set(Some(context.dpi_scale()));
        let zones = [Zone::Start, Zone::Center, Zone::End].map(|zone| self.modules_for(zone));
        let tray = {
            let shown = self.status.tray.borrow();
            TrayFit { icons: shown.on_bar.len(), hidden: !shown.hidden.is_empty() }
        };
        let laid = lay_out_zones(
            &self.spec,
            bar_size,
            [&zones[0], &zones[1], &zones[2]],
            &self.window_list_input(),
            tray,
        );
        let now = std::time::Instant::now();
        let (layout, floating) = self.settled(laid, bar_size);
        self.begin_glide(&layout, bar_size, now);
        self.step_glide(&layout, now);
        let shown = self.shown_layout(floating.as_ref().unwrap_or(&layout), bar_size, now);
        if !self.islands_layered() {
            match self.glide_base(&layout) {
                Some(base) => self.paint_layout_over(context, palette, &base, Some(&layout))?,
                None => {
                    let gliding = self.stepped().or(shown.as_ref()).unwrap_or(&layout);
                    self.paint_layout(context, palette, gliding)?;
                }
            }
        }
        self.layout = layout;
        self.settle_key_focus();
        self.keep_shown(shown);
        self.bar_size = bar_size;
        Ok(())
    }

    /// The look this bar's elements draw in.
    pub(super) fn look<'look>(&'look self, palette: &'look Palette) -> BarLook<'look> {
        BarLook {
            palette,
            spec: &self.spec,
            catalog: self.catalog,
            floating: self.floating,
            attention: self.status.attention,
            badges: self.badge_look(),
            glass: self.glass.as_deref(),
            ground_lent: self.ground_lent,
        }
    }

    /// Draw `layout`: shadows, containers, the console logo's glow,
    /// separators, plates, each element's content clipped to its rect, then
    /// the console's open ticks.
    pub(super) fn paint_layout(
        &self,
        context: &mut RenderContext<'_>,
        palette: &Palette,
        layout: &BarLayout,
    ) -> Result<(), RenderError> {
        self.paint_layout_over(context, palette, layout, Some(layout))
    }

    /// Draw `layout` with the islands of `elevated` casting their shadows,
    /// or none.
    pub(super) fn paint_layout_over(
        &self,
        context: &mut RenderContext<'_>,
        palette: &Palette,
        layout: &BarLayout,
        elevated: Option<&BarLayout>,
    ) -> Result<(), RenderError> {
        let look = self.look(palette);
        if let Some(elevated) = elevated.filter(|_| self.spec.is_islands()) {
            containers::draw_elevation(context, elevated, &look)?;
        }
        containers::draw_containers(context, layout, &look)?;
        if self.status.logo.get().glows(self.spec.is_console(), self.start_picture.borrow().is_some()) {
            self.draw_logo_glow(context, layout, palette)?;
        }
        containers::draw_separators(context, layout, &look)?;
        if let Some((_, step)) = layout.dock_plate() {
            let shown = layout.elements.iter().filter(|element| !self.drag_hides(element.path.item));
            draw_dock_shadows(context, shown.map(|element| (element.visual, self.window_list.slot(element.path.item))), step, &look)?;
        }
        if let Some(sliver) = layout.show_desktop.filter(|_| !self.spec.is_islands()) {
            let tone = SliverTone::of(self.interaction.sliver_hovered, self.interaction.sliver_pressed);
            draw_sliver(context, sliver, (self.spec.orientation(), tone), palette)?;
        }
        for element in &layout.elements {
            if matches!(element.kind, ModuleKind::WindowList | ModuleKind::Media) {
                continue;
            }
            let container = layout.containers[element.container].kind;
            plates::draw_plates(context, element, container, self.state_for(element), &look)?;
        }
        for element in &layout.elements {
            self.paint_content(context, element, layout, &look)?;
        }
        self.draw_progress_line(context, layout, palette)?;
        self.draw_outer_marks(context, layout, &look)?;
        self.draw_merge_ring(context, layout, palette)?;
        if self.spec.is_console() && !self.spec.is_dock() {
            for element in &layout.elements {
                if self.state_for(element).open {
                    plates::draw_open_ticks(context, element.visual, palette)?;
                }
            }
        }
        self.draw_key_focus(context, (layout, elevated.unwrap_or(layout)), palette)
    }

    /// One element's content, clipped to its rect: a window button, or a
    /// widget in its frame.
    pub(super) fn paint_content(
        &self,
        context: &mut RenderContext<'_>,
        element: &PlacedElement,
        layout: &BarLayout,
        look: &BarLook<'_>,
    ) -> Result<(), RenderError> {
        if element.kind == ModuleKind::WindowList {
            return self.draw_window_element(context, element, layout, look);
        }
        let Some(widget) = self.widget_at(element.path) else {
            return Ok(());
        };
        let state = self.state_for(element);
        let look = &if state.open || state.hovered || state.pressed { look.on_plate() } else { *look };
        let frame = |bounds, grown| WidgetFrame {
            bounds,
            grown,
            state,
            compact: element.compact,
            media_fit: layout.media_fit,
            look,
        };
        if let Some((_, step)) = layout.dock_plate() {
            return context.with_clip(element.visual, |context| {
                draw_dock_start(context, element, step, look, state, |context, (tile, grown)| widget.draw(context, &frame(tile, grown)))
            });
        }
        context.with_clip(element.visual, |context| widget.draw(context, &frame(element.visual, 1.0)))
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
            ButtonContent::overflow(hidden)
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
        let look = &if stands_on_plate(&content, state) { look.on_plate() } else { *look };
        context.with_clip(element.visual, |context| {
            draw_window_button(context, element, container, look, content, state)
        })
    }

    /// The console logo's glow, behind the logo of each Start button; none on
    /// the dock, whose logo stands on a plate.
    pub(super) fn draw_logo_glow(
        &self,
        context: &mut RenderContext<'_>,
        layout: &BarLayout,
        palette: &Palette,
    ) -> Result<(), RenderError> {
        if self.spec.is_dock() {
            return Ok(());
        }
        let centers: Vec<_> = layout
            .elements
            .iter()
            .filter(|element| element.kind == ModuleKind::StartButton)
            .map(|element| logo_center(element.visual, element.compact, self.spec.is_islands()))
            .collect();
        draw_start_logo_glow(context, &centers, palette)
    }
}
