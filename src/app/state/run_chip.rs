//! The run chip's window: created once, hidden, and shown beside the Start
//! button of the bar the run started from (or the first bar), 8 DIP off the
//! bar on every edge. It takes clicks and never activation, so Stop never
//! takes the focus from a window a step just opened; a right click opens its
//! menu (`run_chip_menu`). It is drawn again only when what it shows changes,
//! and placed again with it.

// Submodules.
mod run_chip_menu;

// -- Crate Imports --
use super::AppState;
use super::chip_place::{chip_placement, overlaps};
use crate::error::Error;
use crate::platform::{
    Monitor, MouseButton, MouseEvent, PhysicalSize, ScreenRectangle, Window, WindowHandle,
    create_chip_window,
};
use crate::render::{
    Color, DpiScale, MotionScale, Presence, RenderDevice, SurfaceOpacity, WindowSurface,
};
use crate::ui::{LineOffer, PointerEvent, RunChip, RunChipAction};

/// The chip's window and what it shows. Field order is drop order: the
/// surface releases before its window is destroyed.
pub(super) struct ChipInstance {
    pub(super) handle: WindowHandle,
    pub(super) surface: WindowSurface,
    pub(super) chip: RunChip,
    /// A right press on the chip, until its release.
    menu_press: bool,
    shown: bool,
    window: Window,
}

impl ChipInstance {
    pub(super) fn new(
        render_device: &RenderDevice,
        monitors: &[Monitor],
    ) -> Result<ChipInstance, Error> {
        let monitor = monitors
            .iter()
            .find(|monitor| monitor.is_primary)
            .unwrap_or(&monitors[0]);
        let placement = ScreenRectangle {
            left: monitor.work_area.left,
            top: monitor.work_area.top,
            right: monitor.work_area.left + 64,
            bottom: monitor.work_area.top + 64,
        };
        let window = create_chip_window(placement)?;
        let mut surface = render_device.create_window_surface(
            window.handle(),
            PhysicalSize {
                width: 64,
                height: 64,
            },
            monitor.dpi,
            SurfaceOpacity::Translucent,
        )?;
        surface.set_presence(Presence::Hidden, MotionScale::Off)?;
        Ok(ChipInstance {
            handle: window.handle(),
            surface,
            chip: RunChip::default(),
            menu_press: false,
            shown: false,
            window,
        })
    }

    /// Where the chip is on screen, while it shows.
    pub(super) fn bounds(&self) -> Option<ScreenRectangle> {
        self.shown.then(|| self.handle.screen_bounds())
    }
}

impl AppState {
    /// Bring the chip in line with the runner: show, place and draw it, or
    /// hide it.
    pub(super) fn sync_run_chip(&mut self) {
        let view = self.runs.runner.chip_view(std::time::Instant::now());
        let style = self.settings.effective.look.bar_style;
        let catalog = self.catalog();
        let changed = self.runs.chip.chip.set_view(view, style, catalog);
        if !self.runs.chip.chip.is_shown() {
            if std::mem::take(&mut self.runs.chip.shown) {
                self.runs.chip.window.hide();
            }
            self.follow_run_in_chip_menu();
            return;
        }
        // The chip first, so a menu changing rows is placed by the chip as it
        // now stands.
        if changed || !self.runs.chip.shown {
            self.place_and_draw_chip();
        }
        self.follow_run_in_chip_menu();
    }

    /// The bar the chip sits on: the one the run started from, else the
    /// first.
    fn chip_bar(&self) -> Option<WindowHandle> {
        let started = self.runs.started_from.filter(|window| self.bars.iter().any(|bar| bar.handle == *window));
        started.or_else(|| self.bars.first().map(|bar| bar.handle))
    }

    /// Place the chip by the Start button and draw it.
    fn place_and_draw_chip(&mut self) {
        let chip_bar = self.chip_bar();
        let Some(bar) = self.bars.iter().find(|bar| Some(bar.handle) == chip_bar) else {
            return;
        };
        let (dpi, edge, bar_bounds) = (bar.dpi, bar.spec.edge, bar.handle.screen_bounds());
        let work_area = bar.handle.monitor_work_area().unwrap_or(bar.monitor_bounds);
        let scale = DpiScale::from_dots_per_inch(dpi);
        let anchor = bar.bar.start_button_anchor().map(|anchor| anchor.rect);
        let measure = self.render_device.text_core().measure_context();
        let screen_width = scale.physical_to_logical(work_area.width());
        let (width, height) = self.runs.chip.chip.window_size(&measure, screen_width);
        let (width, height) = (
            scale.logical_to_physical(width),
            scale.logical_to_physical(height),
        );
        let center = anchor.map_or((bar_bounds.left, bar_bounds.top), |rect| {
            (
                bar_bounds.left + scale.logical_to_physical((rect.left + rect.right) / 2.0),
                bar_bounds.top + scale.logical_to_physical((rect.top + rect.bottom) / 2.0),
            )
        });
        let placement = chip_placement(edge, bar_bounds, center, work_area, (width, height));
        let moved = self.runs.chip.bounds() != Some(placement);
        let palette = self.settings.palette;
        let instance = &mut self.runs.chip;
        instance.handle.move_to(placement);
        let size = PhysicalSize {
            width: width.max(1) as u32,
            height: height.max(1) as u32,
        };
        let drawn = instance
            .surface
            .resize(size, dpi)
            .and_then(|()| {
                instance
                    .surface
                    .set_presence(Presence::Rest(1.0), MotionScale::Off)
            })
            .and_then(|()| {
                let chip = &mut instance.chip;
                instance
                    .surface
                    .draw(&self.render_device, Color::TRANSPARENT, |context| {
                        chip.draw(context, &palette)
                    })
            });
        match drawn {
            Ok(()) => {
                if !instance.shown {
                    instance.window.show();
                    instance.shown = true;
                }
            }
            Err(error) => self.note_render_failure("run chip draw failed", &error),
        }
        // A surface open from the bar moves off the bar past the chip; the
        // chip's own menu moves with the chip.
        let follows = if self.chip_menu_open() {
            moved
        } else {
            self.flyout.visible && overlaps(self.flyout.handle.screen_bounds(), placement)
        };
        if follows {
            self.place_and_draw_flyout();
        }
    }

    /// Draw the chip again where it is, as asked by the system.
    pub(super) fn redraw_run_chip(&mut self) {
        if self.runs.chip.shown && !self.render_device_lost {
            self.place_and_draw_chip();
        }
    }

    /// A pointer event reached the chip: hover and press, and a button's
    /// answer to the runner.
    pub(super) fn on_chip_mouse_input(&mut self, event: MouseEvent) {
        if self.on_chip_menu_button(event) {
            return;
        }
        let Some(event) = chip_pointer_event(&self.runs.chip.surface, event) else {
            return;
        };
        let (redraw, chosen) = self.runs.chip.chip.on_pointer(event);
        match chosen {
            Some(RunChipAction::Close) => {
                let failure = self.runs.runner.line_offer() == Some(Some(LineOffer::RetryBluetooth));
                self.runs.runner.close();
                self.after_runner_input(Vec::new());
                if failure {
                    self.dismiss_bluetooth_failure();
                }
            }
            Some(RunChipAction::Undo) => {
                self.runs.runner.close();
                self.after_runner_input(Vec::new());
                self.undo_from_line();
            }
            Some(RunChipAction::KeepOff) => self.keep_bluetooth_off(),
            Some(RunChipAction::RetryBluetooth) => self.retry_bluetooth(),
            Some(RunChipAction::HideTaskbar) => self.hide_taskbar_again(),
            Some(RunChipAction::SwitchTo) => self.switch_to_watched(),
            Some(action) => self.answer_run(action),
            None if redraw => self.redraw_run_chip(),
            None => {}
        }
    }
}

/// A mouse event on a chip's window as the chip reads it, in its DIPs: moves,
/// leaving, and the left button.
pub(super) fn chip_pointer_event(surface: &WindowSurface, event: MouseEvent) -> Option<PointerEvent> {
    let local = |position| surface.to_bar_local(position);
    Some(match event {
        MouseEvent::Moved { position } => PointerEvent::Moved {
            position: local(position),
        },
        MouseEvent::Exited | MouseEvent::CaptureLost => PointerEvent::Exited,
        MouseEvent::Pressed {
            button: MouseButton::Left,
            position,
            ..
        } => PointerEvent::Pressed {
            position: local(position),
        },
        MouseEvent::Released {
            button: MouseButton::Left,
            position,
            ..
        } => PointerEvent::Released {
            position: local(position),
        },
        _ => return None,
    })
}
