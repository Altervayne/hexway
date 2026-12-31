//! The run chip's window: created once, hidden, and shown beside the Start
//! button of the bar the run started from (or the first bar), 8 DIP off the
//! bar on every edge, or with no bar in the corner of the screen worked on
//! (`chip_place`). It takes clicks and never activation, so Stop never
//! takes the focus from a window a step just opened; a right click opens its
//! menu (`run_chip_menu`). It is drawn again only when what it shows changes,
//! and placed again with it. It comes in from the bar and fades out in place,
//! clicks passing through as it goes. Beside a dock it sits under its top
//! bar's run cell, and stands in that cell alone while a step runs
//! (`bar_chips`).

// Submodules.
mod bar_chips;
mod chip_pointer;
mod chip_spot;
mod run_chip_menu;

pub(super) use chip_pointer::chip_pointer_event;

// -- Crate Imports --
use super::AppState;
use super::chip_place::overlaps;
use super::start_lifecycle::toward_bar;
use super::surface_exit::SurfaceId;
use crate::error::Error;
use crate::platform::{
    Monitor, MouseEvent, PhysicalSize, ScreenRectangle, Window, WindowHandle,
    create_chip_window,
};
use crate::render::{
    Color, MotionScale, Presence, RenderDevice, SurfaceOpacity, WindowSurface,
};
use crate::ui::motion::CHIP;
use crate::ui::{LineOffer, Page, RunChip, RunChipAction};

/// How long a line stays on the run chip.
pub(super) const LINE_SHOWN_FOR: std::time::Duration = std::time::Duration::from_secs(5);

/// The chip's window and what it shows. Field order is drop order: the
/// surface releases before its window is destroyed.
pub(super) struct ChipInstance {
    pub(super) handle: WindowHandle,
    pub(super) surface: WindowSurface,
    pub(super) chip: RunChip,
    /// A right press on the chip, until its release.
    menu_press: bool,
    pub(super) shown: bool,
    /// The person called it up from a top bar's run cell.
    pub(super) called: bool,
    /// The bars aside for a fullscreen window, as last decided.
    pub(super) covered: Vec<WindowHandle>,
    /// With no bar, the screen a line names for the chip, as one beside a
    /// fullscreen app; else it shows on the screen worked on.
    pub(super) screen: Option<Monitor>,
    pub(super) window: Window,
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
            called: false,
            covered: Vec::new(),
            screen: None,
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
        self.sync_bar_chips();
        let was_shown = self.runs.chip.shown;
        if !self.runs.chip.chip.is_shown() || self.run_stands_in_bar() {
            // It fades out in place, clicks passing through.
            let leaves = self.exit_motion() != MotionScale::Off;
            if std::mem::take(&mut self.runs.chip.shown)
                && !(leaves && self.begin_exit(SurfaceId::RunChip, Presence::FadeOut(CHIP.exit), (false, None)))
            {
                self.hide_left(SurfaceId::RunChip);
            }
            self.follow_run_in_chip_menu();
            self.restand_for_run(false, was_shown, changed);
            return;
        }
        // The chip first, so a menu changing rows is placed by the chip as it
        // now stands.
        self.restand_for_run(true, was_shown, changed);
        self.follow_run_in_chip_menu();
    }

    /// Place the chip where `chip_spot` says, over the chips `below` it, and
    /// draw it.
    pub(super) fn place_and_draw_chip(&mut self, below: &[ScreenRectangle]) {
        let Some((placement, dpi, edge)) = self.chip_spot(below) else {
            return;
        };
        let (width, height) = (placement.width(), placement.height());
        let moved = self.runs.chip.bounds() != Some(placement);
        // Back while it fades out, it turns back from where it is; showing
        // anew, it comes in from the bar.
        if self.exits.is_leaving(SurfaceId::RunChip) {
            self.cancel_exit(SurfaceId::RunChip, false);
        }
        let entry = Presence::ShowFrom { offset: toward_bar(edge, CHIP.enter_distance()), timing: CHIP.enter };
        let (palette, motion) = (self.settings.palette, self.motion_scale);
        let instance = &mut self.runs.chip;
        instance.handle.move_to(placement);
        let size = PhysicalSize {
            width: width.max(1) as u32,
            height: height.max(1) as u32,
        };
        let entering = !instance.shown;
        let drawn = instance
            .surface
            .resize(size, dpi)
            .and_then(|()| if entering { instance.surface.set_presence(entry, motion) } else { Ok(()) })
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
        if self.runs.chip.shown {
            self.stand_chips();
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
            Some(RunChipAction::RemoveFromList) => self.remove_gone_jump_item(),
            Some(RunChipAction::ColourHistory) => {
                self.runs.runner.close();
                self.after_runner_input(Vec::new());
                self.show_colour_history();
            }
            Some(RunChipAction::History) => {
                self.runs.runner.close();
                self.after_runner_input(Vec::new());
                self.open_history_from_run_chip();
            }
            Some(RunChipAction::Keyboard) => {
                self.runs.runner.close();
                self.after_runner_input(Vec::new());
                self.open_settings_on(Page::Keyboard);
            }
            Some(RunChipAction::ModuleCard(module)) => {
                self.runs.runner.close();
                self.after_runner_input(Vec::new());
                self.open_module_card(module);
            }
            Some(action) => self.answer_run(action),
            None if redraw => self.redraw_run_chip(),
            None => {}
        }
    }
}
