//! What glass costs the desktop: the share of the graphics card `dwm.exe`
//! takes and the frames it composes, over a still and a moving picture, with
//! a bar, a panel and a dock over it, without glass and with it in turns.
//! Compare only within one run: the share is not corrected for the card's
//! clock. Run by hand, on a quiet desktop, in a release build:
//!
//! `cargo test --release --lib render::glass::cost_tests -- --ignored --nocapture`

// -- Std Imports --
use std::ffi::c_void;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};
use std::time::{Duration, Instant};

// -- Windows Imports --
use windows::Win32::Graphics::Direct3D::D3D_DRIVER_TYPE_HARDWARE;
use windows::Win32::System::RemoteDesktop::{
    ProcessIdToSessionId, WTS_CURRENT_SERVER_HANDLE, WTS_PROCESS_INFOW, WTSEnumerateProcessesW, WTSFreeMemory,
};
use windows::core::{PCWSTR, PWSTR, w};

// -- Crate Imports --
use super::GlassStudio;
use super::test_stage::{TestWindow, area, pump, pump_waiting};
use crate::platform::{ComApartment, ScreenRectangle, enable_per_monitor_dpi_awareness, flush_composition};
use crate::render::device::create_d3d_device_of_type;
use crate::render::{
    Color, Fill, GlassBlur, GlassCorners, GlassPlate, LogicalRect, RenderDevice, Shape, SurfaceOpacity,
};

const BLUR: GlassBlur = GlassBlur { deviation: 30.0, saturation: 1.0 };
/// The picture, and the windows over it: left, top, width, height, radius.
const PICTURE: (i32, i32) = (1000, 836);
type Place = (i32, i32, i32, i32, f32);
const PLATES: [Place; 3] = [(50, 16, 900, 32, 0.0), (72, 88, 856, 560, 12.0), (207, 696, 586, 72, 20.0)];
/// A dock, and over it an open menu with its submenu.
const MENU: [Place; 3] = [(207, 696, 586, 72, 20.0), (300, 270, 280, 420, 12.0), (584, 420, 240, 200, 12.0)];
/// Start at its most rows, the largest glass there is, over a bar and a dock.
const START: [Place; 3] = [(50, 16, 900, 32, 0.0), (207, 744, 586, 72, 20.0), (72, 52, 856, 728, 12.0)];
const TINT: Color = Color { red: 0.08, green: 0.085, blue: 0.1, alpha: 0.6 };
const LENGTH: Duration = Duration::from_secs(10);
const SETTLE: Duration = Duration::from_secs(2);
/// How often the moving picture draws.
const STEP: Duration = Duration::from_millis(16);

// ###########
// # The GPU #
// ###########

// The performance counters' own entry points, for this measurement alone.
#[link(name = "pdh", kind = "raw-dylib")]
unsafe extern "system" {
    #[link_name = "PdhOpenQueryW"]
    fn open_query(source: PCWSTR, user_data: usize, query: *mut isize) -> u32;
    #[link_name = "PdhAddEnglishCounterW"]
    fn add_english_counter(query: isize, path: PCWSTR, user_data: usize, counter: *mut isize) -> u32;
    #[link_name = "PdhCollectQueryData"]
    fn collect_query_data(query: isize) -> u32;
    #[link_name = "PdhGetFormattedCounterArrayW"]
    fn formatted_counter_array(counter: isize, format: u32, size: *mut u32, count: *mut u32, items: *mut CounterItem) -> u32;
    #[link_name = "PdhCloseQuery"]
    fn close_query(query: isize) -> u32;
}

const FORMAT_DOUBLE: u32 = 0x200;

/// `PDH_FMT_COUNTERVALUE_ITEM_W`, its value read as a double.
#[repr(C)]
#[derive(Clone, Copy)]
struct CounterItem {
    name: PWSTR,
    status: u32,
    value: f64,
}

/// `dwm.exe`'s share of the 3D engine.
struct GpuShare {
    query: isize,
    counter: isize,
    prefix: String,
}

impl GpuShare {
    fn open() -> Option<GpuShare> {
        let mut share = GpuShare { query: 0, counter: 0, prefix: format!("pid_{}_", desktop_compositor()?) };
        // SAFETY: out pointers of a query this value closes, and a
        // terminated path.
        unsafe {
            if open_query(PCWSTR::null(), 0, &mut share.query) != 0 {
                return None;
            }
            let path = w!("\\GPU Engine(*)\\Utilization Percentage");
            if add_english_counter(share.query, path, 0, &mut share.counter) != 0 {
                return None;
            }
            collect_query_data(share.query);
        }
        Some(share)
    }

    /// The share in percent since the last read.
    fn read(&self) -> Option<f64> {
        let (mut size, mut count) = (0, 0);
        // SAFETY: the buffer is as large as the first call asks for, aligned
        // for its items, and the names point into it.
        unsafe {
            if collect_query_data(self.query) != 0 {
                return None;
            }
            formatted_counter_array(self.counter, FORMAT_DOUBLE, &mut size, &mut count, std::ptr::null_mut());
            let room = (size as usize).div_ceil(size_of::<CounterItem>());
            let mut items = vec![CounterItem { name: PWSTR::null(), status: 0, value: 0.0 }; room];
            if room == 0
                || formatted_counter_array(self.counter, FORMAT_DOUBLE, &mut size, &mut count, items.as_mut_ptr()) != 0
            {
                return None;
            }
            let read = items.iter().take(count as usize).filter(|item| item.status <= 1);
            let ours = read.filter(|item| {
                let name = item.name.to_string().unwrap_or_default();
                name.starts_with(&self.prefix) && name.ends_with("engtype_3D")
            });
            Some(ours.map(|item| item.value).sum())
        }
    }
}

impl Drop for GpuShare {
    fn drop(&mut self) {
        if self.query != 0 {
            // SAFETY: the query this value opened, closed once.
            unsafe { close_query(self.query) };
        }
    }
}

/// The process of the `dwm.exe` that composes this session.
fn desktop_compositor() -> Option<u32> {
    let mut session = 0;
    let (mut processes, mut count) = (std::ptr::null_mut::<WTS_PROCESS_INFOW>(), 0);
    // SAFETY: out pointers; the list Windows allocates holds `count` entries
    // with terminated names, and is freed once they are read.
    unsafe {
        ProcessIdToSessionId(std::process::id(), &mut session).ok()?;
        WTSEnumerateProcessesW(Some(WTS_CURRENT_SERVER_HANDLE), 0, 1, &mut processes, &mut count).ok()?;
        let found = std::slice::from_raw_parts(processes, count as usize).iter().find(|process| {
            process.SessionId == session
                && process.pProcessName.to_string().is_ok_and(|name| name.eq_ignore_ascii_case("dwm.exe"))
        });
        let found = found.map(|process| process.ProcessId);
        WTSFreeMemory(processes as *mut c_void);
        found
    }
}

// ##########
// # Frames #
// ##########

/// Counts the frames the desktop composes, on a thread of its own.
struct FrameCount {
    frames: Arc<AtomicU32>,
    ended: Arc<AtomicBool>,
    thread: std::thread::JoinHandle<()>,
}

impl FrameCount {
    fn start() -> FrameCount {
        let (frames, ended) = (Arc::new(AtomicU32::new(0)), Arc::new(AtomicBool::new(false)));
        let (counted, over) = (Arc::clone(&frames), Arc::clone(&ended));
        let thread = std::thread::spawn(move || {
            while !over.load(Ordering::Relaxed) && flush_composition() {
                counted.fetch_add(1, Ordering::Relaxed);
            }
        });
        FrameCount { frames, ended, thread }
    }

    fn end(self) -> u32 {
        self.ended.store(true, Ordering::Relaxed);
        let _ = self.thread.join();
        self.frames.load(Ordering::Relaxed)
    }
}

// ###############
// # Measurement #
// ###############

/// The picture and the windows over it.
struct Scene {
    device: RenderDevice,
    picture: TestWindow,
    places: [Place; 3],
    windows: Vec<TestWindow>,
    studio: GlassStudio,
}

impl Scene {
    fn new(device: RenderDevice, places: [Place; 3]) -> Scene {
        let stage = area(PICTURE.0, PICTURE.1);
        let mut picture = TestWindow::over(&device, stage, SurfaceOpacity::Opaque);
        picture.draw_stripes(&device, None);
        let windows = places.map(|(left, top, width, height, _)| {
            let (left, top) = (stage.left + left, stage.top + top);
            let place = ScreenRectangle { left, top, right: left + width, bottom: top + height };
            TestWindow::over(&device, place, SurfaceOpacity::Translucent)
        });
        Scene { device, picture, places, windows: windows.into(), studio: GlassStudio::default() }
    }

    /// Give every window glass, or none past the first `kept`, under the same
    /// drawing.
    fn dress(&mut self, glass: bool, kept: usize) {
        for (index, (window, (_, _, width, height, radius))) in self.windows.iter_mut().zip(self.places).enumerate() {
            let bounds = LogicalRect { left: 0.0, top: 0.0, right: width as f32, bottom: height as f32 };
            if glass || index < kept {
                let plate = GlassPlate { bounds, corners: GlassCorners::rounded(radius), bite: None };
                window.surface.set_glass(&self.studio, &[plate], BLUR).expect("glass");
            } else {
                window.surface.clear_glass().expect("none");
            }
            window.draw(&self.device, |context| {
                context.fill_shape(&Shape::RoundedRect { bounds, radius }, Fill::Solid(TINT)).expect("the tint");
            });
        }
    }

    /// The picture, still or moving, for `length`.
    fn run(&mut self, moving: bool, length: Duration) {
        if !moving {
            return pump(length);
        }
        let begun = Instant::now();
        let mut step = 0;
        while begun.elapsed() < length {
            step += 1;
            self.picture.draw_stripes(&self.device, Some(step * 4));
            while begun.elapsed() < STEP * step as u32 {
                pump_waiting();
                std::thread::sleep(Duration::from_millis(1));
            }
        }
    }
}

#[test]
#[ignore = "opens windows for about two minutes and measures the graphics card; run by hand"]
fn measure_what_glass_costs_the_desktop() {
    measure(PLATES, 0);
}

/// The dock keeps its glass: what is measured is the menu's own.
#[test]
#[ignore = "opens windows for about two minutes and measures the graphics card; run by hand"]
fn measure_what_an_open_menu_s_glass_costs_over_a_dock_s() {
    measure(MENU, 1);
}

/// The top bar and a dock keep theirs: what is measured is Start's own, over
/// the dock's head, at its tallest.
#[test]
#[ignore = "opens windows for about two minutes and measures the graphics card; run by hand"]
fn measure_what_start_s_glass_costs_over_a_bar_and_a_dock() {
    measure(START, 2);
}

/// The windows at `places` without glass and with it in turns, the first
/// `kept` on glass throughout.
fn measure(places: [Place; 3], kept: usize) {
    let _ = enable_per_monitor_dpi_awareness();
    let _apartment = ComApartment::enter_single_threaded();
    let direct3d = create_d3d_device_of_type(D3D_DRIVER_TYPE_HARDWARE).expect("a graphics card");
    let mut scene = Scene::new(RenderDevice::on(direct3d, D3D_DRIVER_TYPE_HARDWARE).expect("a render device"), places);
    let share = GpuShare::open();
    if share.is_none() {
        println!("the GPU counters or dwm.exe cannot be read: frames alone");
    }
    println!("{:<8} {:<8} {:>10} {:>12}", "picture", "windows", "dwm GPU %", "frames / s");
    for moving in [false, true] {
        for glass in [false, true, false, true] {
            scene.dress(glass, kept);
            scene.run(moving, SETTLE);
            let _ = share.as_ref().and_then(GpuShare::read);
            let frames = FrameCount::start();
            let begun = Instant::now();
            scene.run(moving, LENGTH);
            let used = share.as_ref().and_then(GpuShare::read);
            let per_second = f64::from(frames.end()) / begun.elapsed().as_secs_f64();
            let used = used.map_or_else(|| "?".to_owned(), |used| format!("{used:.2}"));
            let (picture, windows) = (if moving { "moving" } else { "still" }, if glass { "glass" } else { "no blur" });
            println!("{picture:<8} {windows:<8} {used:>10} {per_second:>12.1}");
        }
    }
    assert!(!scene.studio.has_failed());
}
