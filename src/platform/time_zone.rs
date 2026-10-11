//! Zones from Windows' own data: ICU (`icuin.dll`, kept current by Windows
//! Update) for every named zone, IANA ids as Google writes them and Windows
//! ids as Outlook writes them, and the local zone read by its key each time
//! it is asked for. ICU picks its default zone once per process and keeps
//! it, so after a person crosses zones with automatic time zone on, the
//! default would stay behind; the local zone is opened by name instead, from
//! `GetDynamicTimeZoneInformation`.

// -- Std Imports --
use std::ffi::c_void;

// -- Windows Imports --
use windows::Win32::Globalization::{
    UCAL_DST_OFFSET, UCAL_GREGORIAN, UCAL_ZONE_OFFSET, UErrorCode, U_ZERO_ERROR, ucal_close,
    ucal_get, ucal_getCanonicalTimeZoneID, ucal_getTimeZoneIDForWindowsID, ucal_open,
    ucal_setMillis,
};
use windows::Win32::System::Time::{DYNAMIC_TIME_ZONE_INFORMATION, GetDynamicTimeZoneInformation};
use windows::core::PCSTR;

// -- Crate Imports --
use crate::calendar::{FixedOffset, ZoneProvider, ZoneRules};

/// `GetDynamicTimeZoneInformation`'s answers for a failure and for a zone in
/// its daylight period.
const TIME_ZONE_ID_INVALID: u32 = u32::MAX;
const TIME_ZONE_ID_DAYLIGHT: u32 = 2;

/// The longest zone id read back from ICU.
const ZONE_ID_CAPACITY: usize = 128;

fn failed(status: UErrorCode) -> bool {
    status.0 > 0
}

/// A zone opened in ICU, closed on drop. Not `Send`: ICU calendars are
/// used on the thread that opened them.
struct IcuZone {
    calendar: *mut *mut c_void,
}

impl IcuZone {
    /// The zone an IANA id names, when ICU knows it.
    fn open(id: &[u16]) -> Option<IcuZone> {
        let mut canonical = [0u16; ZONE_ID_CAPACITY];
        let mut system = 0i8;
        let mut status = U_ZERO_ERROR;
        // SAFETY: both buffers outlive the call and their lengths are passed.
        unsafe {
            ucal_getCanonicalTimeZoneID(
                id.as_ptr(),
                id.len() as i32,
                canonical.as_mut_ptr(),
                canonical.len() as i32,
                &mut system,
                &mut status,
            );
        }
        if failed(status) {
            return None;
        }
        let mut status = U_ZERO_ERROR;
        // SAFETY: `id` outlives the call; a null locale is ICU's default.
        let calendar = unsafe {
            ucal_open(id.as_ptr(), id.len() as i32, PCSTR::null(), UCAL_GREGORIAN, &mut status)
        };
        (!failed(status) && !calendar.is_null()).then_some(IcuZone { calendar })
    }
}

impl Drop for IcuZone {
    fn drop(&mut self) {
        // SAFETY: the calendar was opened by `ucal_open` and is closed once.
        unsafe { ucal_close(self.calendar) };
    }
}

impl ZoneRules for IcuZone {
    fn offset_at(&self, instant: i64) -> i32 {
        let mut status = U_ZERO_ERROR;
        // SAFETY: the calendar is open; setting its time and reading two of
        // its fields touch nothing else.
        let milliseconds = unsafe {
            ucal_setMillis(self.calendar, instant as f64 * 1000.0, &mut status);
            ucal_get(self.calendar.cast(), UCAL_ZONE_OFFSET, &mut status)
                + ucal_get(self.calendar.cast(), UCAL_DST_OFFSET, &mut status)
        };
        if failed(status) { 0 } else { milliseconds / 1000 }
    }
}

/// The IANA id ICU maps the Windows zone id `windows_id` to.
fn iana_for_windows(windows_id: &[u16]) -> Option<Vec<u16>> {
    let mut id = [0u16; ZONE_ID_CAPACITY];
    let mut status = U_ZERO_ERROR;
    // SAFETY: both buffers outlive the call and their lengths are passed; a
    // null region asks for the zone's main mapping.
    let length = unsafe {
        ucal_getTimeZoneIDForWindowsID(
            windows_id.as_ptr(),
            windows_id.len() as i32,
            PCSTR::null(),
            id.as_mut_ptr(),
            id.len() as i32,
            &mut status,
        )
    };
    let length = usize::try_from(length).ok().filter(|length| *length > 0)?;
    (!failed(status) && length <= id.len()).then(|| id[..length].to_vec())
}

/// Windows' zones, through ICU.
pub struct WindowsZones;

impl ZoneProvider for WindowsZones {
    fn resolve(&self, id: &str) -> Option<Box<dyn ZoneRules>> {
        let id: Vec<u16> = id.trim().encode_utf16().collect();
        if id.is_empty() || id.len() >= ZONE_ID_CAPACITY {
            return None;
        }
        let zone = IcuZone::open(&id).or_else(|| IcuZone::open(&iana_for_windows(&id)?))?;
        Some(Box::new(zone))
    }

    fn local(&self) -> Box<dyn ZoneRules> {
        let mut information = DYNAMIC_TIME_ZONE_INFORMATION::default();
        // SAFETY: fills the structure it is handed.
        let period = unsafe { GetDynamicTimeZoneInformation(&mut information) };
        // Windows' bias is minutes to add to local time to reach UTC.
        let bias = |extra: i32| FixedOffset(-(information.Bias + extra) * 60);
        if period == TIME_ZONE_ID_INVALID {
            return Box::new(FixedOffset(0));
        }
        if information.DynamicDaylightTimeDisabled {
            return Box::new(bias(0));
        }
        let key: Vec<u16> = information
            .TimeZoneKeyName
            .iter()
            .copied()
            .take_while(|unit| *unit != 0)
            .collect();
        let opened = iana_for_windows(&key).and_then(|id| IcuZone::open(&id));
        match opened {
            Some(zone) => Box::new(zone),
            None if period == TIME_ZONE_ID_DAYLIGHT => Box::new(bias(information.DaylightBias)),
            None => Box::new(bias(information.StandardBias)),
        }
    }
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::WindowsZones;
    use crate::calendar::ZoneProvider;

    /// 1 July 2026, 12:00 UTC, and 1 January 2026, 12:00 UTC.
    const JULY: i64 = 1_782_907_200;
    const JANUARY: i64 = 1_767_268_800;

    #[test]
    fn windows_knows_iana_and_windows_ids_with_their_summer_time() {
        let zones = WindowsZones;
        let paris = zones.resolve("Europe/Paris").expect("Paris");
        assert_eq!(paris.offset_at(JULY), 7200);
        assert_eq!(paris.offset_at(JANUARY), 3600);
        let outlook = zones.resolve("Romance Standard Time").expect("a Windows id");
        assert_eq!(outlook.offset_at(JULY), 7200);
        let tokyo = zones.resolve("Asia/Tokyo").expect("Tokyo");
        assert_eq!(tokyo.offset_at(JULY), 9 * 3600);
        let new_york = zones.resolve("America/New_York").expect("New York");
        assert_eq!(new_york.offset_at(JANUARY), -5 * 3600);
        assert!(zones.resolve("Mars/Olympus").is_none());
        assert!(zones.resolve("").is_none());
    }

    #[test]
    fn the_local_zone_answers_an_offset_within_a_day() {
        let offset = WindowsZones.local().offset_at(JULY);
        assert!(offset.abs() <= 14 * 3600);
    }
}
