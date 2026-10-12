//! The words of the network, the radios and the power: the cluster's Wide
//! rows, the quick settings panel's tiles, its network row, its rows that
//! open Windows' own pages and its footer, the cluster's menu, and the run
//! chip's line while Bluetooth waits to be kept off. A network's name comes
//! from Windows and is a value, never a word here.

// -- Crate Imports --
use crate::locale::{Catalog, TemplateKey, TextKey};
use crate::ui::status::BatteryShown;

/// What carries the connection, and Windows' verdict on it.
pub const NETWORK_WIFI: TextKey = TextKey::new("status.network.wifi");
pub const NETWORK_ETHERNET: TextKey = TextKey::new("status.network.ethernet");
pub const NETWORK_NOT_CONNECTED: TextKey = TextKey::new("status.network.not_connected");
pub const NETWORK_INTERNET: TextKey = TextKey::new("status.network.internet");
pub const NETWORK_NO_INTERNET: TextKey = TextKey::new("status.network.no_internet");
/// Today's rates beside the verdict. {down}, {up}: a rate as telemetry
/// writes it.
pub const NETWORK_RATES: TemplateKey<2> = TemplateKey::new("status.network.rates", ["down", "up"]);

/// The radio tiles: their names, their states, and the waits.
pub const RADIO_WIFI: TextKey = TextKey::new("status.radio.wifi");
pub const RADIO_BLUETOOTH: TextKey = TextKey::new("status.radio.bluetooth");
pub const RADIO_ON: TextKey = TextKey::new("status.radio.on");
pub const RADIO_OFF: TextKey = TextKey::new("status.radio.off");
pub const RADIO_CONNECTED: TextKey = TextKey::new("status.radio.connected");
pub const RADIO_TURNING_ON: TextKey = TextKey::new("status.radio.turning_on");
pub const RADIO_TURNING_OFF: TextKey = TextKey::new("status.radio.turning_off");
pub const RADIO_UNAVAILABLE: TextKey = TextKey::new("status.radio.unavailable");
/// The strip under the tiles: Bluetooth waiting to be kept off, and a
/// change Windows refused.
pub const GUARD_QUESTION: TextKey = TextKey::new("status.guard_question");
pub const KEEP_OFF: TextKey = TextKey::new("status.keep_off");
pub const RADIO_REFUSED: TextKey = TextKey::new("status.radio.refused");
/// The run chip's line while Bluetooth waits to be kept off, and once kept
/// off. {seconds}: the seconds left.
pub const GUARD_LINE: TemplateKey<1> = TemplateKey::new("status.guard_line", ["seconds"]);
pub const KEPT_OFF: TextKey = TextKey::new("status.kept_off");
/// The run chip's line when Bluetooth could not be turned back on.
pub const GUARD_FAILED: TextKey = TextKey::new("status.guard_failed");

/// The rows that open Windows' own pages, and what each says it does.
pub const OPENS_SETTINGS: TextKey = TextKey::new("status.opens_settings");
pub const LINK_AIRPLANE: TextKey = TextKey::new("status.link.airplane");
pub const LINK_DO_NOT_DISTURB: TextKey = TextKey::new("status.link.do_not_disturb");
pub const LINK_NIGHT_LIGHT: TextKey = TextKey::new("status.link.night_light");
pub const LINK_ENERGY_SAVER: TextKey = TextKey::new("status.link.energy_saver");
pub const LINK_POWER_MODE: TextKey = TextKey::new("status.link.power_mode");
pub const POWER_MODE_EFFICIENCY: TextKey = TextKey::new("status.power_mode.efficiency");
pub const POWER_MODE_BALANCED: TextKey = TextKey::new("status.power_mode.balanced");
pub const POWER_MODE_PERFORMANCE: TextKey = TextKey::new("status.power_mode.performance");

/// The battery. {value}: its percent. {hours}, {minutes}: Windows' own
/// estimate. {time}: the estimate as `BATTERY_HOURS` or `BATTERY_MINUTES`
/// writes it. {percent}: `BATTERY_PERCENT`.
pub const BATTERY_PERCENT: TemplateKey<1> = TemplateKey::new("status.battery.percent", ["value"]);
pub const BATTERY_HOURS: TemplateKey<2> = TemplateKey::new("status.battery.hours", ["hours", "minutes"]);
pub const BATTERY_MINUTES: TemplateKey<1> = TemplateKey::new("status.battery.minutes", ["minutes"]);
pub const BATTERY_LEFT: TemplateKey<1> = TemplateKey::new("status.battery.left", ["time"]);
pub const BATTERY_CHARGING: TextKey = TextKey::new("status.battery.charging");
pub const BATTERY_FULL: TextKey = TextKey::new("status.battery.full");
pub const BATTERY_WIDE_TIME: TemplateKey<2> = TemplateKey::new("status.battery.wide_time", ["percent", "time"]);
pub const BATTERY_WIDE_CHARGING: TemplateKey<1> = TemplateKey::new("status.battery.wide_charging", ["percent"]);

/// The cluster's menu.
pub const NETWORK_SETTINGS: TextKey = TextKey::new("status.network_settings");
pub const POWER_SETTINGS: TextKey = TextKey::new("status.power_settings");

/// A battery's percent as written, or "--" when Windows does not know it.
pub fn battery_percent(battery: &BatteryShown, catalog: &Catalog) -> String {
    match battery.percent {
        Some(percent) => catalog.fill(BATTERY_PERCENT, [&percent.to_string()]),
        None => "--".to_owned(),
    }
}

/// Windows' estimate in its largest two units: "3 h 12 min", "45 min".
fn battery_time(minutes: u32, catalog: &Catalog) -> String {
    match (minutes / 60, minutes % 60) {
        (0, minutes) => catalog.fill(BATTERY_MINUTES, [&minutes.to_string()]),
        (hours, minutes) => catalog.fill(BATTERY_HOURS, [&hours.to_string(), &minutes.to_string()]),
    }
}

/// What the battery is doing, under its percent: charging, full, or the
/// time Windows says is left; nothing when it says nothing.
pub fn battery_state(battery: &BatteryShown, catalog: &Catalog) -> Option<String> {
    if battery.charging {
        return Some(catalog.text(BATTERY_CHARGING).to_owned());
    }
    if battery.full {
        return Some(catalog.text(BATTERY_FULL).to_owned());
    }
    let minutes = battery.minutes_left?;
    Some(catalog.fill(BATTERY_LEFT, [&battery_time(minutes, catalog)]))
}

/// A Wide bar's battery row: the percent, then charging or the time left.
pub fn battery_wide(battery: &BatteryShown, catalog: &Catalog) -> String {
    let percent = battery_percent(battery, catalog);
    match battery.minutes_left {
        _ if battery.charging => catalog.fill(BATTERY_WIDE_CHARGING, [&percent]),
        Some(minutes) if !battery.full => {
            catalog.fill(BATTERY_WIDE_TIME, [&percent, &battery_time(minutes, catalog)])
        }
        _ => percent,
    }
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::{battery_percent, battery_state, battery_wide};
    use crate::locale::Catalog;
    use crate::ui::status::BatteryShown;

    fn battery(percent: Option<u8>, charging: bool, full: bool, minutes_left: Option<u32>) -> BatteryShown {
        BatteryShown { percent, charging, full, minutes_left }
    }

    #[test]
    fn the_battery_says_what_windows_knows_and_nothing_more() {
        let english = Catalog::english();
        let draining = battery(Some(84), false, false, Some(192));
        assert_eq!(battery_percent(&draining, english), "84%");
        assert_eq!(battery_state(&draining, english).as_deref(), Some("3 h 12 min left"));
        assert_eq!(battery_wide(&draining, english), "84%, 3 h 12 min");
        let short = battery(Some(9), false, false, Some(45));
        assert_eq!(battery_state(&short, english).as_deref(), Some("45 min left"));
        let charging = battery(Some(50), true, false, None);
        assert_eq!(battery_state(&charging, english).as_deref(), Some("Charging"));
        assert_eq!(battery_wide(&charging, english), "50%, charging");
        let full = battery(Some(100), false, true, None);
        assert_eq!(battery_state(&full, english).as_deref(), Some("Fully charged"));
        assert_eq!(battery_wide(&full, english), "100%");
        let unknown = battery(None, false, false, None);
        assert_eq!(battery_percent(&unknown, english), "--");
        assert_eq!(battery_state(&unknown, english), None, "no estimate is never a guess");
    }

    #[test]
    fn french_keeps_each_number_beside_its_unit() {
        let french = Catalog::bundled("fr").expect("bundled");
        let draining = battery(Some(84), false, false, Some(192));
        assert_eq!(battery_wide(&draining, french), "84\u{A0}%, 3\u{A0}h 12\u{A0}min");
        assert_eq!(battery_state(&draining, french).as_deref(), Some("3\u{A0}h 12\u{A0}min restantes"));
    }
}
