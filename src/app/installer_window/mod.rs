//! The installer's window as a running program, for Setup and for the
//! uninstaller alike: its window, render device and surface, the view, and
//! the driver that carries out what the buttons ask and reads what its
//! worker reports. The UI thread only draws and routes input; the worker it
//! drives does the work and wakes it through a posted message, the view
//! drawing from whole models the driver hands it, so a dropped wake loses
//! nothing. The loop ends when the driver says the window closes.

// Submodules.
mod folder_picker;
mod open_outside;
mod placement;

pub(in crate::app) use open_outside::open_outside;

// -- Std Imports --
use std::path::PathBuf;
use std::time::{Duration, Instant};

// -- Crate Imports --
use crate::app::caption_logo::CaptionLogo;
use crate::app::input_words::{start_key_event, start_pointer_event};
use crate::app::own_window_icon::OwnWindowIcon;
use crate::config::BarStyle;
use crate::error::Error;
use crate::locale::Catalog;
use crate::platform::{
    CaptionButton, CaptionHitMap, CloseSource, InstallerWindow, KeyEvent, MouseEvent, PhysicalSize,
    ScreenRectangle, SystemCommand, SystemEvent, TimerId, WindowEventHandler, WindowHandle, WorkerMessage,
    WorkerPoster, create_installer_window, double_click_time, request_exit, run_message_loop,
};
use crate::render::theme::Palette;
use crate::render::{DpiScale, LogicalRect, RenderDevice, SurfaceOpacity, WindowSurface};
use crate::ui::{InstallerAction, InstallerModel, InstallerOutcome, InstallerView, installer_caption_buttons};
use folder_picker::FolderPicker;
use placement::{fallback_size, installer_client, installer_monitor, logical_size};

/// The one-shot wake for a confirm arming.
const ARMING_TIMER: TimerId = TimerId(1);

/// What the window does after the driver acted.
pub(in crate::app) enum Reply {
    Nothing,
    Show(Box<InstallerModel>),
    /// Show Windows' folder picker, titled so, opening in that folder.
    PickFolder { title: String, start: PathBuf },
    /// Close the window and end the program.
    Close,
}

/// What Setup and the uninstaller each do with the window's actions.
pub(in crate::app) trait InstallerDriver {
    /// Carry out what the person asked.
    fn act(&mut self, action: InstallerAction) -> Reply;
    /// The worker reported: what to show now.
    fn on_report(&mut self) -> Reply;
    /// The person is asked whether to stop: the run waits at its commit
    /// point until they answer.
    fn hold(&mut self, held: bool);
    /// The window now shows the language with this tag.
    fn language_shown(&mut self, _tag: &str) {}
    /// The folder picker closed with what it picked.
    fn folder_picked(&mut self, _picked: Result<Option<PathBuf>, String>) -> Reply {
        Reply::Nothing
    }
    /// Note `line`, a failure of the window's own, where the driver keeps
    /// its account of the run; on the error stream unless it keeps one.
    fn note(&mut self, line: String) {
        eprintln!("{line}");
    }
}

/// The window, what draws it, and its driver. Field order is drop order:
/// the driver stops its worker first, the surface goes before the window,
/// and the icon outlives the window showing it.
struct InstallerHost<D: InstallerDriver> {
    driver: D,
    view: InstallerView,
    palette: Palette,
    surface: WindowSurface,
    render_device: RenderDevice,
    window: InstallerWindow,
    handle: WindowHandle,
    dpi: u32,
    logo: CaptionLogo,
    picker: FolderPicker,
    icon: OwnWindowIcon,
}

/// How the window looks and speaks.
pub(in crate::app) struct WindowLook {
    pub(in crate::app) catalog: &'static Catalog,
    pub(in crate::app) style: BarStyle,
    pub(in crate::app) palette: Palette,
}

/// Open the window on `model`, run it until it closes, then hand the driver
/// back for what the run came to. The driver is made once the window exists,
/// with the poster its worker wakes the window through.
pub(in crate::app) fn run_installer_window<D: InstallerDriver>(
    model: InstallerModel,
    look: WindowLook,
    make_driver: impl FnOnce(WorkerPoster) -> D,
) -> Result<D, Error> {
    let monitor = installer_monitor().ok_or(crate::platform::Error::NoMonitorsAvailable)?;
    let (client, size) = installer_client(&monitor);
    let double_click = double_click_time();
    let view = InstallerView::new(model, look.catalog, look.style, double_click);
    let dips = (size.width as u32, size.height as u32);
    let window = create_installer_window(client, monitor.dpi, dips, view.title())?;
    let handle = window.handle();
    let dpi = handle.dpi();
    let physical = fallback_size(handle.client_size(), client);
    let render_device = RenderDevice::new()?;
    let surface = render_device.create_window_surface(handle, physical, dpi, SurfaceOpacity::Opaque)?;
    let border = look.palette.stroke_subtle;
    let channel = |value: f32| (value.clamp(0.0, 1.0) * 255.0).round() as u32;
    handle.set_frame_look(
        (channel(border.red) << 16) | (channel(border.green) << 8) | channel(border.blue),
        look.style == BarStyle::Premium,
    );
    let mut host = InstallerHost {
        driver: make_driver(handle.worker_poster()),
        view,
        palette: look.palette,
        surface,
        render_device,
        window,
        handle,
        dpi,
        logo: CaptionLogo::default(),
        picker: FolderPicker::default(),
        icon: OwnWindowIcon::default(),
    };
    host.view.set_size(logical_size(physical, dpi));
    host.icon.follow(handle, dpi, &host.render_device, &host.palette);
    host.draw();
    host.window.window().show_activated();
    run_message_loop(&mut host)?;
    let InstallerHost { driver, surface, window, icon, .. } = host;
    drop(surface);
    drop(window);
    drop(icon);
    Ok(driver)
}

impl<D: InstallerDriver> InstallerHost<D> {
    /// Draw the window, then hand its caption's buttons to the hit test.
    fn draw(&mut self) {
        self.logo.upload_for(self.dpi, &self.render_device);
        let (view, palette) = (&mut self.view, &self.palette);
        let drawn = self.surface.draw(&self.render_device, palette.surface_base, |context| view.draw(context, palette));
        if let Err(error) = drawn {
            self.driver.note(format!("hexway: the window did not draw: {error}"));
            self.rebuild_device();
            return;
        }
        let scale = DpiScale::from_dots_per_inch(self.dpi);
        let physical = |rect: LogicalRect| ScreenRectangle {
            left: scale.logical_to_physical(rect.left),
            top: scale.logical_to_physical(rect.top),
            right: scale.logical_to_physical(rect.right),
            bottom: scale.logical_to_physical(rect.bottom),
        };
        let [minimize, close] = installer_caption_buttons(self.view_width());
        self.handle.set_caption_hit_map(CaptionHitMap {
            caption_bottom: scale.logical_to_physical(crate::ui::INSTALLER_CAPTION_HEIGHT),
            resize_band: 0,
            buttons: vec![(CaptionButton::Minimize, physical(minimize)), (CaptionButton::Close, physical(close))],
            controls: Vec::new(),
        });
    }

    fn view_width(&self) -> f32 {
        logical_size(self.handle.client_size(), self.dpi).width
    }

    /// A lost device: make a new one and a surface on it, then draw again.
    fn rebuild_device(&mut self) {
        let size = self.handle.client_size();
        let rebuilt = RenderDevice::new().and_then(|device| {
            let surface = device.create_window_surface(self.handle, size, self.dpi, SurfaceOpacity::Opaque)?;
            Ok((device, surface))
        });
        match rebuilt {
            Ok((device, surface)) => {
                self.surface = surface;
                self.render_device = device;
                self.handle.invalidate_all();
            }
            Err(error) => self.driver.note(format!("hexway: the window cannot draw: {error}")),
        }
    }

    /// Draw again when asked, and carry out what the outcome asks; nothing
    /// is carried out while the folder picker is up.
    fn follow(&mut self, outcome: InstallerOutcome) {
        let reply = match self.picker.let_through(outcome.action) {
            InstallerAction::None => Reply::Nothing,
            InstallerAction::Minimize => {
                self.handle.post_system_command(SystemCommand::Minimize);
                Reply::Nothing
            }
            InstallerAction::Language(tag) => {
                if let Some(catalog) = Catalog::bundled(&tag) {
                    self.view.set_catalog(catalog);
                    self.handle.set_title(self.view.title());
                    self.driver.language_shown(&tag);
                }
                Reply::Nothing
            }
            action => self.driver.act(action),
        };
        self.driver.hold(self.view.asks_to_stop());
        self.answer(reply);
        if outcome.redraw {
            self.handle.invalidate_all();
        }
        if let Some(at) = self.view.wake_at() {
            let wait = at.saturating_duration_since(Instant::now()) + Duration::from_millis(1);
            let _ = self.handle.start_interval_timer(ARMING_TIMER, wait);
        }
    }

    fn answer(&mut self, reply: Reply) {
        match reply {
            Reply::Nothing => {}
            Reply::Show(model) => {
                self.view.set_model(*model);
                self.handle.invalidate_all();
            }
            Reply::PickFolder { title, start } => self.pick_folder(title, start),
            Reply::Close => request_exit(),
        }
    }
}

impl<D: InstallerDriver> WindowEventHandler for InstallerHost<D> {
    fn on_redraw(&mut self, _window: WindowHandle) {
        self.draw();
    }

    fn on_timer(&mut self, window: WindowHandle, timer: TimerId) {
        window.stop_timer(timer);
        self.handle.invalidate_all();
    }

    fn on_worker_message(&mut self, _window: WindowHandle, _message: WorkerMessage) {
        self.take_pick();
        let reply = self.driver.on_report();
        self.answer(reply);
        // A new page closes a question the run was waiting on.
        self.driver.hold(self.view.asks_to_stop());
    }

    fn on_resize(&mut self, _window: WindowHandle, physical_size: PhysicalSize, dpi: u32) {
        if physical_size.width == 0 || physical_size.height == 0 {
            return;
        }
        if let Err(error) = self.surface.resize(physical_size, dpi) {
            self.driver.note(format!("hexway: the window did not follow its new size: {error}"));
            return;
        }
        self.dpi = dpi;
        self.view.set_size(logical_size(physical_size, dpi));
        self.icon.follow(self.handle, dpi, &self.render_device, &self.palette);
        self.draw();
    }

    fn on_mouse_input(&mut self, _window: WindowHandle, event: MouseEvent) {
        let event = start_pointer_event(event, |position| self.surface.to_bar_local(position));
        let outcome = self.view.on_pointer(event, Instant::now());
        self.follow(outcome);
    }

    fn on_key_input(&mut self, _window: WindowHandle, event: KeyEvent) {
        let Some(event) = start_key_event(event) else {
            return;
        };
        let outcome = self.view.on_key(event, Instant::now());
        self.follow(outcome);
    }

    fn on_activation_changed(&mut self, _window: WindowHandle, becoming_active: bool, _other: Option<WindowHandle>) {
        self.view.set_active(becoming_active);
        self.handle.invalidate_all();
    }

    fn on_close_requested(&mut self, _window: WindowHandle, _source: CloseSource) {
        if !self.picker.lets_close() {
            return;
        }
        let outcome = self.view.on_close_box(Instant::now());
        self.follow(outcome);
    }

    fn on_system_event(&mut self, _event: SystemEvent) {}
}
