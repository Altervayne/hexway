//! The tray's pictures over time. Each one asked for is noted by its icon,
//! serial and key, at every size and ink it was asked at. A picture that
//! lands is its icon's fallback from then on, unless a newer one landed
//! first, whatever the icon shows by then, so an app sending pictures faster
//! than they decode still leaves one to show. Every older picture of that
//! icon is retired, and so is every picture of an icon that left; a retired
//! picture leaves the device once no bar, face or banner draws its serial,
//! so an app that sends its picture again and again never fills the device.

// -- Crate Imports --
use super::super::AppState;
use crate::ui::StatusPanel;

/// The pictures asked for, each `(icon, serial, key)`; what has landed, each
/// `(icon, serial)`; and what is retired, each `(serial, key)`.
type Asked = Vec<(u64, u64, u64)>;
type Landed = Vec<(u64, u64)>;
type Retired = Vec<(u64, u64)>;

/// The picture of `icon`'s `serial` under `key` reached the device: it lands
/// unless a newer one of the icon did, and every older one of the icon is
/// retired, this one too when it came late.
pub(super) fn arrive((asked, landed, retired): (&mut Asked, &mut Landed, &mut Retired), icon: u64, serial: u64, key: u64) {
    let newest = match landed.iter_mut().find(|(landed_icon, _)| *landed_icon == icon) {
        Some((_, newest)) => {
            *newest = (*newest).max(serial);
            *newest
        }
        None => {
            landed.push((icon, serial));
            serial
        }
    };
    asked.retain(|(asked_icon, asked_serial, asked_key)| {
        let older = *asked_icon == icon && *asked_serial < newest;
        if older {
            retired.push((*asked_serial, *asked_key));
        }
        !older
    });
    if serial < newest && !retired.iter().any(|(_, retired_key)| *retired_key == key) {
        retired.push((serial, key));
    }
}

/// Forget what has landed of icons not in `live`, and retire their pictures.
pub(super) fn prune_landed((asked, landed, retired): (&mut Asked, &mut Landed, &mut Retired), live: &[u64]) {
    landed.retain(|(icon, _)| live.contains(icon));
    asked.retain(|(icon, serial, key)| {
        let gone = !live.contains(icon);
        if gone {
            retired.push((*serial, *key));
        }
        !gone
    });
}

/// The keys of the retired pictures whose serial nothing in `drawn` draws,
/// taken out of `retired`; the others wait.
pub(super) fn undrawn(retired: &mut Retired, drawn: &[u64]) -> Vec<u64> {
    let mut keys = Vec::new();
    retired.retain(|(serial, key)| {
        let still = drawn.contains(serial);
        if !still {
            keys.push(*key);
        }
        still
    });
    keys
}

impl AppState {
    /// Note that the picture of `icon`'s `serial` is asked for under `key`.
    pub(super) fn note_tray_request(&mut self, icon: u64, serial: u64, key: u64) {
        if !self.tray.pictures.iter().any(|(_, _, noted)| *noted == key) {
            self.tray.pictures.push((icon, serial, key));
        }
    }

    /// The picture `key` of `icon`'s `serial` is on the device.
    pub(super) fn land_tray_picture(&mut self, icon: u64, serial: u64, key: u64) {
        let side = &mut self.tray;
        arrive((&mut side.pictures, &mut side.landed, &mut side.retired), icon, serial, key);
        self.drop_undrawn_tray_pictures();
    }

    /// Only the icons `live` live on: what others landed and asked for goes.
    pub(super) fn forget_gone_tray_pictures(&mut self, live: &[u64]) {
        let side = &mut self.tray;
        prune_landed((&mut side.pictures, &mut side.landed, &mut side.retired), live);
    }

    /// Let the device go of every retired picture nothing draws any more.
    pub(in crate::app::state) fn drop_undrawn_tray_pictures(&mut self) {
        if self.tray.retired.is_empty() {
            return;
        }
        let mut drawn: Vec<u64> = self.bars.iter().flat_map(|bar| bar.bar.tray_serials()).collect();
        if let Some(StatusPanel::Tray(panel)) = self.status_flyout.panel.as_ref() {
            drawn.extend(panel.serials());
        }
        drawn.extend(self.banner_serials());
        let keys = undrawn(&mut self.tray.retired, &drawn);
        if !keys.is_empty() {
            self.render_device.drop_images(&keys);
        }
    }
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::{arrive, prune_landed, undrawn};

    #[test]
    fn pictures_sent_faster_than_they_land_still_leave_one_to_fall_back_on() {
        // Icon 1 sent serials 5, 6 and 7, each asked at two sizes; 5 and 6 land
        // while it already shows 7.
        let mut asked = vec![(1, 5, 50), (1, 5, 51), (1, 6, 60), (1, 7, 70), (2, 3, 30)];
        let (mut landed, mut retired) = (Vec::new(), Vec::new());
        arrive((&mut asked, &mut landed, &mut retired), 1, 5, 50);
        assert_eq!(landed, [(1, 5)], "it lands whatever the icon shows now");
        arrive((&mut asked, &mut landed, &mut retired), 1, 6, 60);
        assert_eq!(landed, [(1, 6)], "the newer one is the fallback");
        assert_eq!(retired, [(5, 50), (5, 51)], "every size of the older one");
        assert_eq!(asked, [(1, 6, 60), (1, 7, 70), (2, 3, 30)], "the newest and the next stay, another icon's too");
        arrive((&mut asked, &mut landed, &mut retired), 1, 5, 51);
        assert_eq!(landed, [(1, 6)], "a late one never takes over");
        assert_eq!(retired, [(5, 50), (5, 51)], "and is retired once");
    }

    #[test]
    fn a_retired_picture_leaves_once_nothing_draws_it() {
        let mut retired = vec![(5, 50), (5, 51), (6, 60)];
        assert_eq!(undrawn(&mut retired, &[6, 7]), [50, 51]);
        assert_eq!(retired, [(6, 60)], "a bar still draws 6");
        assert_eq!(undrawn(&mut retired, &[7]), [60]);
        assert!(retired.is_empty());
    }

    #[test]
    fn an_icon_that_left_takes_its_fallback_and_its_pictures_with_it() {
        let (mut asked, mut landed, mut retired) = (vec![(1, 6, 60), (2, 3, 30)], vec![(1, 6), (2, 3)], Vec::new());
        prune_landed((&mut asked, &mut landed, &mut retired), &[2]);
        assert_eq!(landed, [(2, 3)]);
        assert_eq!(asked, [(2, 3, 30)]);
        assert_eq!(retired, [(6, 60)]);
    }
}
