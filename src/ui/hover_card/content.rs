//! What each card says, from what the bar and the application already show:
//! the clock's long date with the year, its week while week numbers are on
//! and each world clock; the status cluster's three states in words; the
//! Notifications element's state; an indicator's use.

// -- Crate Imports --
use super::CardContent;
use crate::calendar::CivilDate;
use crate::locale::{Catalog, TemplateKey, TextKey};
use crate::ui::copy::{
    LINK_AIRPLANE, NETWORK_ETHERNET, NETWORK_INTERNET, NETWORK_NOT_CONNECTED, NETWORK_NO_INTERNET, NETWORK_WIFI,
    ShownText, VOLUME_NO_OUTPUT, battery_wide, bell_lines, indicator_lines,
};
use crate::ui::status::{
    BatteryShown, IndicatorKind, IndicatorsShown, LinkShown, NetworkShown, QuietShown, VolumeShown, WorldClockLine,
};

/// The clock's card. {week}: the week's number; {time}: a world clock's
/// time; {place}: its name, with "tomorrow" or "yesterday" when its date
/// differs.
const WEEK: TemplateKey<1> = TemplateKey::new("shell.card_week", ["week"]);
const WORLD: TemplateKey<2> = TemplateKey::new("shell.card_world", ["time", "place"]);
/// The cluster's card. {kind}: Wi-Fi or Ethernet; {verdict}: whether it
/// reaches the internet; {device}: the output's name; {value}: 0 to 100.
const NETWORK: TemplateKey<2> = TemplateKey::new("shell.card_network", ["kind", "verdict"]);
const VOLUME: TemplateKey<2> = TemplateKey::new("shell.card_volume", ["device", "value"]);
const MUTED: TemplateKey<1> = TemplateKey::new("shell.card_muted", ["device"]);
const VOLUME_WORD: TextKey = TextKey::new("shell.volume");

/// The clock's card for `date`: its week when `week` is given, then the
/// world clocks.
pub fn clock_card(date: CivilDate, week: Option<u8>, world: &[WorldClockLine], catalog: &Catalog) -> CardContent {
    let mut lines: Vec<String> = week.map(|week| catalog.fill(WEEK, [&week.to_string()])).into_iter().collect();
    for clock in world {
        let wall = clock.time.wall;
        let time = format!("{:02}:{:02}", wall.hour(), wall.minute());
        let place = crate::ui::status::world_place(clock, catalog);
        lines.push(catalog.fill(WORLD, [&time, &place]));
    }
    CardContent {
        title: Some(crate::ui::status::long_date(catalog, date)),
        lines,
    }
}

/// The status cluster's card: the network, the volume and the battery, each
/// only when the cluster shows it.
pub fn cluster_card(
    network: Option<(&NetworkShown, bool)>,
    volume: Option<(VolumeShown, Option<&ShownText>)>,
    battery: Option<&BatteryShown>,
    catalog: &Catalog,
) -> CardContent {
    let mut lines = Vec::new();
    match network {
        Some((_, true)) => lines.push(catalog.text(LINK_AIRPLANE).to_owned()),
        Some((NetworkShown::NotConnected, false)) => lines.push(catalog.text(NETWORK_NOT_CONNECTED).to_owned()),
        Some((NetworkShown::Connected { link, internet, name }, false)) => {
            let kind = match (name, link) {
                (Some(name), _) => name.as_str().to_owned(),
                (None, LinkShown::Wireless) => catalog.text(NETWORK_WIFI).to_owned(),
                (None, LinkShown::Wired) => catalog.text(NETWORK_ETHERNET).to_owned(),
            };
            let verdict = catalog.text(if *internet { NETWORK_INTERNET } else { NETWORK_NO_INTERNET });
            lines.push(catalog.fill(NETWORK, [&kind, verdict]));
        }
        Some((NetworkShown::Unknown, false)) | None => {}
    }
    if let Some((shown, device)) = volume {
        let device = device.map_or_else(|| catalog.text(VOLUME_WORD).to_owned(), |name| name.as_str().to_owned());
        match shown {
            VolumeShown::Level { muted: true, .. } => lines.push(catalog.fill(MUTED, [&device])),
            VolumeShown::Level { level, .. } => lines.push(catalog.fill(VOLUME, [&device, &level.to_string()])),
            VolumeShown::NoOutput => lines.push(catalog.text(VOLUME_NO_OUTPUT).to_owned()),
            VolumeShown::Unknown => {}
        }
    }
    if let Some(battery) = battery {
        lines.push(battery_wide(battery, catalog));
    }
    CardContent { title: None, lines }
}

/// The Notifications element's card.
pub fn bell_card(quiet: QuietShown, catalog: &Catalog) -> CardContent {
    CardContent {
        title: None,
        lines: bell_lines(quiet, catalog),
    }
}

/// An indicator's card; empty when it does not show.
pub fn indicator_card(kind: IndicatorKind, shown: &IndicatorsShown, catalog: &Catalog) -> CardContent {
    CardContent {
        title: None,
        lines: indicator_lines(kind, shown, catalog),
    }
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::{clock_card, cluster_card};
    use crate::calendar::CivilDate;
    use crate::locale::Catalog;
    use crate::ui::copy::ShownText;
    use crate::ui::status::{BatteryShown, LinkShown, NetworkShown, VolumeShown};

    #[test]
    fn the_clock_card_names_the_date_with_its_year_and_the_week_only_when_asked() {
        let english = Catalog::english();
        let date = CivilDate::new(2026, 9, 30).expect("a date");
        let card = clock_card(date, Some(40), &[], english);
        assert_eq!(card.title.as_deref(), Some("Wednesday, 30 September 2026"));
        assert_eq!(card.lines, ["Week 40"]);
        assert!(clock_card(date, None, &[], english).lines.is_empty());
    }

    #[test]
    fn the_cluster_card_says_each_state_it_shows() {
        let english = Catalog::english();
        let network = NetworkShown::Connected { link: LinkShown::Wireless, internet: true, name: None };
        let device = ShownText::clean("Speakers");
        let battery = BatteryShown { percent: Some(84), charging: false, full: false, minutes_left: Some(192) };
        let card = cluster_card(
            Some((&network, false)),
            Some((VolumeShown::Level { level: 42, muted: false }, Some(&device))),
            Some(&battery),
            english,
        );
        assert_eq!(card.lines, ["Wi-Fi: Internet access", "Speakers: 42%", "84%, 3 h 12 min"]);
        let muted = cluster_card(None, Some((VolumeShown::Level { level: 42, muted: true }, None)), None, english);
        assert_eq!(muted.lines, ["Volume: muted"]);
        let airplane = cluster_card(Some((&NetworkShown::NotConnected, true)), None, None, english);
        assert_eq!(airplane.lines, ["Airplane mode"]);
        let unread = cluster_card(Some((&NetworkShown::Unknown, false)), Some((VolumeShown::Unknown, None)), None, english);
        assert!(unread.lines.is_empty(), "nothing read says nothing");
    }
}
