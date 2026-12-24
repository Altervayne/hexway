//! The power state, on the UI thread: whether the machine runs on its
//! charger, its battery (none on a desktop), energy saver, and the power
//! mode Windows' slider sets. Nothing polls. The host hears
//! `WM_POWERBROADCAST` for the settings registered here and for a resume;
//! each becomes a pending event, and the state is read again whole on
//! delivery, so a broadcast dropped or merged loses nothing. Energy saver's
//! own setting carries its state in the broadcast, kept here as it comes;
//! the power mode arrives through a callback of Windows' that only stores it
//! and signals the host. The battery saver mode also says energy saver is
//! on, and Windows calls back with the mode at once, so registering waits a
//! bounded moment for that first call: energy saver is known before the
//! first frame. Everything registered is released on drop.

// -- Std Imports --
use std::cell::Cell;
use std::sync::atomic::{AtomicI32, Ordering};
use std::time::{Duration, Instant};

// -- Windows Imports --
use windows::Win32::Foundation::{HANDLE, HWND, LPARAM, LRESULT, WPARAM};
use windows::Win32::System::Power::{
    EFFECTIVE_POWER_MODE, EFFECTIVE_POWER_MODE_V2, EffectivePowerModeBalanced, EffectivePowerModeBatterySaver,
    EffectivePowerModeBetterBattery,
    EffectivePowerModeHighPerformance, EffectivePowerModeMaxPerformance, GetSystemPowerStatus, HPOWERNOTIFY,
    POWERBROADCAST_SETTING, PowerRegisterForEffectivePowerModeNotifications,
    PowerUnregisterFromEffectivePowerModeNotifications, RegisterPowerSettingNotification, SYSTEM_POWER_STATUS,
    UnregisterPowerSettingNotification,
};
use windows::Win32::System::SystemServices::{
    GUID_ACDC_POWER_SOURCE, GUID_BATTERY_PERCENTAGE_REMAINING, GUID_POWER_SAVING_STATUS,
};
use windows::Win32::UI::WindowsAndMessaging::{
    DEVICE_NOTIFY_WINDOW_HANDLE, PBT_APMPOWERSTATUSCHANGE, PBT_APMRESUMEAUTOMATIC, PBT_APMRESUMESUSPEND,
    PBT_APMSUSPEND, PBT_POWERSETTINGCHANGE,
};
use windows::core::GUID;

// -- Crate Imports --
use super::message_loop::with_current_handler;
use super::system_event::{SystemEvent, note_system_event};
use super::window::WindowHandle;
use super::window_state::is_host_window;
use super::worker_wakeup::WorkerPoster;

/// `GUID_ENERGY_SAVER_STATUS` (winnt.h): energy saver off, standard or high
/// savings, the setting that replaces `GUID_POWER_SAVING_STATUS` on newer
/// Windows. Not in the bindings, so spelled here.
const ENERGY_SAVER_STATUS: GUID = GUID::from_u128(0x550e8400_e29b_41d4_a716_446655440000);

/// `BatteryFlag`'s bits and values, and the "unknown" readings.
const NO_SYSTEM_BATTERY: u8 = 128;
const CHARGING: u8 = 8;
const UNKNOWN_FLAG: u8 = 255;
const UNKNOWN_PERCENT: u8 = 255;
const UNKNOWN_SECONDS: u32 = u32::MAX;

/// The power mode Windows reports, until it reports one.
const MODE_UNKNOWN: i32 = -1;
static POWER_MODE: AtomicI32 = AtomicI32::new(MODE_UNKNOWN);
/// How long registering waits for Windows' first power mode, and how often
/// it looks.
const FIRST_MODE_WAIT: Duration = Duration::from_millis(100);
const FIRST_MODE_LOOK: Duration = Duration::from_millis(5);

thread_local! {
    /// Energy saver's state as its setting last broadcast it.
    static ENERGY_SAVER: Cell<Option<u32>> = const { Cell::new(None) };
}

/// The battery, when the machine has one.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct BatteryReading {
    /// `None` when Windows does not know.
    pub percent: Option<u8>,
    pub charging: bool,
    /// Windows' own estimate of the time left on battery, when it gives one.
    pub seconds_left: Option<u32>,
}

/// The power state as last read.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PowerReading {
    /// `None` when Windows does not know.
    pub on_charger: Option<bool>,
    pub battery: Option<BatteryReading>,
    pub energy_saver: bool,
}

/// The power mode slider's three places.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PowerMode {
    BestEfficiency,
    Balanced,
    BestPerformance,
}

/// The power state now.
pub fn read_power_status() -> PowerReading {
    reading_now().0
}

/// Whether energy saver is on, or `None` when Windows would not say.
pub fn energy_saver_on() -> Option<bool> {
    let (reading, answered) = reading_now();
    (answered || reading.energy_saver).then_some(reading.energy_saver)
}

/// The power state now, and whether Windows answered. Without an answer it
/// reads as "no battery, not known".
fn reading_now() -> (PowerReading, bool) {
    let mut status = SYSTEM_POWER_STATUS::default();
    // SAFETY: fills a status of ours; a failure leaves the defaults.
    let answered = unsafe { GetSystemPowerStatus(&mut status) }.is_ok();
    if !answered {
        status = SYSTEM_POWER_STATUS {
            ACLineStatus: UNKNOWN_FLAG,
            BatteryFlag: NO_SYSTEM_BATTERY,
            ..SYSTEM_POWER_STATUS::default()
        };
    }
    let mode = EFFECTIVE_POWER_MODE(POWER_MODE.load(Ordering::SeqCst));
    (reading_of(&status, ENERGY_SAVER.with(Cell::get), mode), answered)
}

/// The power mode Windows reported last, `None` until it reports one or for
/// a mode outside the slider (a game or mixed reality overlay).
pub fn power_mode() -> Option<PowerMode> {
    mode_of(EFFECTIVE_POWER_MODE(POWER_MODE.load(Ordering::SeqCst)))
}

/// What `status`, energy saver's broadcast state and the power `mode` say.
fn reading_of(status: &SYSTEM_POWER_STATUS, energy_saver: Option<u32>, mode: EFFECTIVE_POWER_MODE) -> PowerReading {
    let flag = status.BatteryFlag;
    let battery = (flag == UNKNOWN_FLAG || flag & NO_SYSTEM_BATTERY == 0).then(|| BatteryReading {
        percent: (status.BatteryLifePercent != UNKNOWN_PERCENT).then_some(status.BatteryLifePercent.min(100)),
        charging: flag != UNKNOWN_FLAG && flag & CHARGING != 0,
        seconds_left: (status.BatteryLifeTime != UNKNOWN_SECONDS).then_some(status.BatteryLifeTime),
    });
    PowerReading {
        on_charger: match status.ACLineStatus {
            0 => Some(false),
            1 => Some(true),
            _ => None,
        },
        battery,
        energy_saver: status.SystemStatusFlag == 1
            || energy_saver.is_some_and(|state| state > 0)
            || mode == EffectivePowerModeBatterySaver,
    }
}

/// The slider's place each effective mode stands for; the battery saver, game
/// and mixed reality modes stand for none.
const MODES: [(EFFECTIVE_POWER_MODE, PowerMode); 4] = [
    (EffectivePowerModeBetterBattery, PowerMode::BestEfficiency),
    (EffectivePowerModeBalanced, PowerMode::Balanced),
    (EffectivePowerModeHighPerformance, PowerMode::BestPerformance),
    (EffectivePowerModeMaxPerformance, PowerMode::BestPerformance),
];

fn mode_of(mode: EFFECTIVE_POWER_MODE) -> Option<PowerMode> {
    MODES.iter().find(|(effective, _)| *effective == mode).map(|(_, place)| *place)
}

/// Answer `WM_POWERBROADCAST`: on the host, a power setting change or a
/// change of power source becomes `PowerChanged`, a resume `Resumed`, the
/// machine going to sleep `Suspending`, kept pending and delivered when no
/// handler is on the stack. Always `TRUE`.
pub(super) fn receive_power_broadcast(window: HWND, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    let kind = wparam.0 as u32;
    if kind == PBT_POWERSETTINGCHANGE {
        note_energy_saver(lparam);
    }
    if let Some(event) = broadcast_event(kind).filter(|_| is_host_window(window)) {
        note_system_event(event);
        with_current_handler(|_| {});
    }
    LRESULT(1)
}

/// The pending event a power broadcast of `kind` becomes, if any.
fn broadcast_event(kind: u32) -> Option<SystemEvent> {
    match kind {
        PBT_POWERSETTINGCHANGE | PBT_APMPOWERSTATUSCHANGE => Some(SystemEvent::PowerChanged),
        PBT_APMRESUMEAUTOMATIC | PBT_APMRESUMESUSPEND => Some(SystemEvent::Resumed),
        PBT_APMSUSPEND => Some(SystemEvent::Suspending),
        _ => None,
    }
}

/// Keep energy saver's state when `lparam` carries its setting.
fn note_energy_saver(lparam: LPARAM) {
    if lparam.0 == 0 {
        return;
    }
    // SAFETY: for `PBT_POWERSETTINGCHANGE`, `lparam` points at the setting
    // Windows broadcast, whose data holds `DataLength` bytes from `Data`.
    let state = unsafe {
        let setting = &*(lparam.0 as *const POWERBROADCAST_SETTING);
        (setting.PowerSetting == ENERGY_SAVER_STATUS && setting.DataLength >= 4)
            .then(|| std::ptr::read_unaligned(setting.Data.as_ptr() as *const u32))
    };
    if let Some(state) = state {
        ENERGY_SAVER.with(|kept| kept.set(Some(state)));
    }
}

/// Windows' power mode callback: keep the mode and signal the host whose
/// bits are `context`.
unsafe extern "system" fn on_power_mode(mode: EFFECTIVE_POWER_MODE, context: *const core::ffi::c_void) {
    POWER_MODE.store(mode.0, Ordering::SeqCst);
    let _ = WorkerPoster::for_bits(context as isize).post_signal(SystemEvent::PowerChanged);
}

/// The power notifications registered on the host. Released when dropped,
/// before the host goes.
pub struct PowerNotifications {
    settings: Vec<HPOWERNOTIFY>,
    mode: Option<usize>,
}

impl PowerNotifications {
    /// Register the host for the power settings Hexway shows and for the
    /// power mode. What Windows refuses is left out, never fatal.
    pub fn register(host: WindowHandle) -> PowerNotifications {
        let recipient = HANDLE(host.hwnd().0);
        let guids = [GUID_ACDC_POWER_SOURCE, GUID_BATTERY_PERCENTAGE_REMAINING, GUID_POWER_SAVING_STATUS, ENERGY_SAVER_STATUS];
        let settings = guids
            .iter()
            // SAFETY: registers the host window, ours and alive, for one
            // setting; each handle is unregistered in `drop`.
            .filter_map(|guid| unsafe { RegisterPowerSettingNotification(recipient, guid, DEVICE_NOTIFY_WINDOW_HANDLE) }.ok())
            .collect();
        let mut registration = std::ptr::null_mut();
        let context = host.hwnd().0 as *const core::ffi::c_void;
        // SAFETY: the callback reads its context as the host's bits only to
        // post to it; the registration is released in `drop`.
        let registered = unsafe {
            PowerRegisterForEffectivePowerModeNotifications(EFFECTIVE_POWER_MODE_V2, Some(on_power_mode), Some(context), &mut registration)
        };
        if registered.is_ok() {
            let deadline = Instant::now() + FIRST_MODE_WAIT;
            while POWER_MODE.load(Ordering::SeqCst) == MODE_UNKNOWN && Instant::now() < deadline {
                std::thread::sleep(FIRST_MODE_LOOK);
            }
        }
        PowerNotifications {
            settings,
            mode: registered.is_ok().then_some(registration as usize),
        }
    }
}

impl Drop for PowerNotifications {
    fn drop(&mut self) {
        for handle in self.settings.drain(..) {
            // SAFETY: a handle `register` received, released once.
            unsafe {
                let _ = UnregisterPowerSettingNotification(handle);
            }
        }
        if let Some(registration) = self.mode.take() {
            // SAFETY: the registration `register` received, released once.
            unsafe {
                let _ = PowerUnregisterFromEffectivePowerModeNotifications(registration as *const core::ffi::c_void);
            }
        }
    }
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::{PowerMode, broadcast_event, mode_of, read_power_status, reading_of};
    use crate::platform::system_event::SystemEvent;
    use windows::Win32::UI::WindowsAndMessaging::{
        PBT_APMPOWERSTATUSCHANGE, PBT_APMRESUMEAUTOMATIC, PBT_APMRESUMESUSPEND, PBT_APMSUSPEND, PBT_POWERSETTINGCHANGE,
    };
    use windows::Win32::System::Power::{EFFECTIVE_POWER_MODE, EffectivePowerModeBatterySaver, SYSTEM_POWER_STATUS};

    /// A mode that says nothing of energy saver.
    const BALANCED: EFFECTIVE_POWER_MODE = EFFECTIVE_POWER_MODE(2);

    fn status(line: u8, flag: u8, percent: u8, saver: u8, seconds: u32) -> SYSTEM_POWER_STATUS {
        SYSTEM_POWER_STATUS {
            ACLineStatus: line,
            BatteryFlag: flag,
            BatteryLifePercent: percent,
            SystemStatusFlag: saver,
            BatteryLifeTime: seconds,
            BatteryFullLifeTime: u32::MAX,
        }
    }

    #[test]
    fn a_desktop_has_no_battery_and_a_laptop_says_what_it_knows() {
        let desktop = reading_of(&status(1, 128, 255, 0, u32::MAX), None, BALANCED);
        assert_eq!((desktop.battery, desktop.on_charger, desktop.energy_saver), (None, Some(true), false));
        let charging = reading_of(&status(1, 8 | 1, 84, 0, u32::MAX), None, BALANCED).battery.expect("a battery");
        assert_eq!((charging.percent, charging.charging, charging.seconds_left), (Some(84), true, None));
        let draining = reading_of(&status(0, 2, 9, 1, 11_520), None, BALANCED);
        assert_eq!(draining.on_charger, Some(false));
        assert!(draining.energy_saver);
        let battery = draining.battery.expect("a battery");
        assert_eq!((battery.percent, battery.charging, battery.seconds_left), (Some(9), false, Some(11_520)));
        let unknown = reading_of(&status(255, 255, 255, 0, u32::MAX), None, BALANCED);
        let battery = unknown.battery.expect("an unknown flag still shows a battery");
        assert_eq!((battery.percent, battery.charging, unknown.on_charger), (None, false, None));
    }

    #[test]
    fn energy_saver_reads_from_either_the_old_flag_or_its_own_setting() {
        let plugged = status(1, 128, 255, 0, u32::MAX);
        assert!(!reading_of(&plugged, None, BALANCED).energy_saver);
        assert!(!reading_of(&plugged, Some(0), BALANCED).energy_saver);
        assert!(reading_of(&plugged, Some(1), BALANCED).energy_saver);
        assert!(reading_of(&plugged, Some(2), BALANCED).energy_saver);
        assert!(reading_of(&status(1, 128, 255, 1, u32::MAX), Some(0), BALANCED).energy_saver);
        assert!(reading_of(&plugged, None, EffectivePowerModeBatterySaver).energy_saver, "the saver mode, before any broadcast");
    }

    #[test]
    fn the_power_modes_map_to_the_sliders_places_and_overlays_to_none() {
        let mode = |value| mode_of(EFFECTIVE_POWER_MODE(value));
        assert_eq!(mode(1), Some(PowerMode::BestEfficiency));
        assert_eq!(mode(2), Some(PowerMode::Balanced));
        assert_eq!((mode(3), mode(4)), (Some(PowerMode::BestPerformance), Some(PowerMode::BestPerformance)));
        assert_eq!((mode(0), mode(5), mode(6), mode(-1)), (None, None, None, None));
    }

    #[test]
    fn a_setting_or_the_source_changing_reads_the_power_again_and_a_resume_and_a_sleep_are_their_own_events() {
        assert_eq!(broadcast_event(PBT_POWERSETTINGCHANGE), Some(SystemEvent::PowerChanged));
        assert_eq!(broadcast_event(PBT_APMPOWERSTATUSCHANGE), Some(SystemEvent::PowerChanged));
        assert_eq!(broadcast_event(PBT_APMRESUMEAUTOMATIC), Some(SystemEvent::Resumed));
        assert_eq!(broadcast_event(PBT_APMRESUMESUSPEND), Some(SystemEvent::Resumed));
        assert_eq!(broadcast_event(PBT_APMSUSPEND), Some(SystemEvent::Suspending), "a recording stops before the sleep");
    }

    #[test]
    fn the_real_power_status_reads_without_failing() {
        let reading = read_power_status();
        if let Some(battery) = reading.battery {
            assert!(battery.percent.is_none_or(|percent| percent <= 100));
        }
    }
}
