//! Hexway's own app windows as they came to the front, beside the model's:
//! the model holds other processes' windows alone and counts each time one
//! comes forward, so an own window is kept with the count at the time. A bar
//! then names an own window in place of the one the model names there only
//! when it came forward after it.

/// The own windows that came to the front, the latest last, each with the
/// model's count when it did.
#[derive(Debug)]
pub(in crate::app) struct OwnFronts<Own> {
    seen: Vec<(Own, u64)>,
}

impl<Own> Default for OwnFronts<Own> {
    fn default() -> OwnFronts<Own> {
        OwnFronts { seen: Vec::new() }
    }
}

impl<Own: Copy + PartialEq> OwnFronts<Own> {
    /// `front` is the own window in front now, if one is, the model having
    /// counted to `count`; those not `open` any more are forgotten.
    pub(in crate::app) fn follow(&mut self, front: Option<Own>, count: u64, open: impl Fn(Own) -> bool) {
        self.seen.retain(|(own, _)| Some(*own) != front && open(*own));
        self.seen.extend(front.map(|own| (own, count)));
    }

    /// Whether `front`, in front now, is the latest known to be, the model
    /// having counted to `count`.
    pub(in crate::app) fn knows(&self, front: Own, count: u64) -> bool {
        self.seen.last() == Some(&(front, count))
    }

    /// The own window to name where `stands` says which are in sight: the
    /// latest in front there, unless the app window that would be named, last
    /// in front at `other`, came forward since.
    pub(in crate::app) fn named(&self, stands: impl Fn(Own) -> bool, other: Option<u64>) -> Option<Own> {
        let (own, count) = self.seen.iter().rev().find(|(own, _)| stands(*own))?;
        other.is_none_or(|other| other <= *count).then_some(*own)
    }
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::OwnFronts;
    use crate::app::windows::app_name::named_window;
    use crate::app::windows::model::{WindowEntry, WindowModel};
    use crate::app::windows::model_tests::entry_of;

    const SCREEN: &str = "\\\\.\\DISPLAY1";
    const SETTINGS: char = 'S';
    const EDITOR: char = 'E';

    /// The model and the own windows as the app keeps them, on one screen.
    #[derive(Default)]
    struct Desk {
        model: WindowModel,
        fronts: OwnFronts<char>,
    }

    #[derive(Debug, PartialEq)]
    enum Named {
        App(isize),
        Own(char),
    }

    impl Desk {
        fn with_apps(apps: &[isize]) -> Desk {
            let mut desk = Desk::default();
            for bits in apps {
                let mut reading = entry_of(*bits, "C:\\app.exe").reading;
                reading.screen = Some(SCREEN.to_owned());
                desk.model.take_reading(reading, &mut |_| Default::default());
            }
            desk.model.release_held();
            desk
        }

        /// The app window came to the front.
        fn app(&mut self, bits: isize) {
            self.model.came_forward(bits);
            self.sees(None);
        }

        /// The names are made again with `front` in front.
        fn sees(&mut self, front: Option<char>) {
            self.fronts.follow(front, self.model.count(), |_| true);
        }

        fn named(&self) -> Option<Named> {
            self.named_with(|_| true)
        }

        fn named_with(&self, stands: impl Fn(char) -> bool) -> Option<Named> {
            let active = self.model.active().map(WindowEntry::bits);
            let entry = named_window(self.model.entries(), active, SCREEN, |_| false, |bits| bits.first().copied());
            let own = self.fronts.named(stands, entry.map(|entry| entry.last_active));
            own.map(Named::Own).or(entry.map(|entry| Named::App(entry.bits())))
        }
    }

    #[test]
    fn an_own_window_in_front_is_named_until_another_comes_to_the_front() {
        let mut desk = Desk::with_apps(&[1, 2]);
        desk.sees(Some(SETTINGS));
        assert_eq!(desk.named(), Some(Named::Own(SETTINGS)), "before any app came forward");
        desk.app(1);
        assert_eq!(desk.named(), Some(Named::App(1)));
        desk.sees(Some(SETTINGS));
        assert_eq!(desk.named(), Some(Named::Own(SETTINGS)));
        desk.sees(Some(EDITOR));
        assert_eq!(desk.named(), Some(Named::Own(EDITOR)), "the later of two");
        desk.app(1);
        assert_eq!(desk.named(), Some(Named::App(1)), "the same app again");
        desk.app(2);
        assert_eq!(desk.named(), Some(Named::App(2)));
    }

    #[test]
    fn a_surface_of_hexways_keeps_the_name_of_what_it_opened_over() {
        let mut desk = Desk::with_apps(&[1]);
        desk.app(1);
        desk.sees(Some(SETTINGS));
        desk.sees(None);
        assert_eq!(desk.named(), Some(Named::Own(SETTINGS)), "over Settings");
        desk.app(1);
        desk.sees(None);
        assert_eq!(desk.named(), Some(Named::App(1)), "over an app, Settings behind it");
        desk.model.came_forward(77);
        desk.sees(None);
        assert_eq!(desk.named(), Some(Named::App(1)), "over the desktop");
    }

    #[test]
    fn an_app_heard_of_late_does_not_take_the_name_from_the_own_window_in_front() {
        let mut desk = Desk::with_apps(&[1]);
        desk.sees(Some(SETTINGS));
        desk.model.came_forward(1);
        desk.sees(Some(SETTINGS));
        assert_eq!(desk.named(), Some(Named::Own(SETTINGS)));
    }

    #[test]
    fn an_own_window_back_in_front_after_an_app_is_news_and_one_that_stayed_is_not() {
        let mut desk = Desk::with_apps(&[1]);
        let knows = |desk: &Desk, own| desk.fronts.knows(own, desk.model.count());
        assert!(!knows(&desk, SETTINGS));
        desk.sees(Some(SETTINGS));
        assert!(knows(&desk, SETTINGS));
        assert!(!knows(&desk, EDITOR));
        desk.app(1);
        assert!(!knows(&desk, SETTINGS), "an app was in front between");
    }

    #[test]
    fn an_apps_dialog_in_front_gives_the_name_to_the_app_it_belongs_to() {
        let owners = |bits: isize| match bits {
            // A message box over a dialog of app 1.
            51 => Some(50),
            50 => Some(1),
            _ => None,
        };
        let mut desk = Desk::with_apps(&[1, 2]);
        for dialog in [50, 51] {
            desk.app(1);
            desk.sees(Some(SETTINGS));
            desk.model.came_forward_owned(dialog, owners);
            desk.sees(None);
            assert_eq!(desk.named(), Some(Named::App(1)), "over Settings, by {dialog}");
            assert!(desk.model.active().is_none(), "the dialog itself is no listed window");
            desk.app(2);
            desk.model.came_forward_owned(dialog, owners);
            assert_eq!(desk.named(), Some(Named::App(1)), "over another app, by {dialog}");
        }
        let mut tracked = entry_of(50, "C:\\app.exe").reading;
        tracked.screen = Some(SCREEN.to_owned());
        tracked.cloaked = true;
        desk.model.take_reading(tracked, &mut |_| Default::default());
        desk.model.came_forward_owned(50, owners);
        assert_eq!(desk.model.entry(1).map(|app| app.last_active), Some(desk.model.count()), "a dialog tracked but not listed");
        desk.sees(Some(SETTINGS));
        desk.model.came_forward_owned(77, owners);
        desk.sees(None);
        assert_eq!(desk.named(), Some(Named::Own(SETTINGS)), "the desktop has no owner");
        desk.model.came_forward_owned(60, |_| Some(60));
        assert_eq!(desk.named(), Some(Named::Own(SETTINGS)), "owners in a ring end");
    }

    #[test]
    fn an_own_window_out_of_sight_or_elsewhere_gives_the_name_to_the_next() {
        let mut desk = Desk::with_apps(&[1]);
        desk.app(1);
        desk.sees(Some(SETTINGS));
        desk.sees(Some(EDITOR));
        assert_eq!(desk.named_with(|own| own == SETTINGS), Some(Named::Own(SETTINGS)));
        assert_eq!(desk.named_with(|_| false), Some(Named::App(1)));
        assert_eq!(Desk::default().named(), None);
    }

    #[test]
    fn a_closed_own_window_is_forgotten() {
        let mut desk = Desk::with_apps(&[1]);
        desk.app(1);
        desk.sees(Some(SETTINGS));
        desk.sees(Some(EDITOR));
        desk.fronts.follow(None, desk.model.count(), |own| own == SETTINGS);
        assert_eq!(desk.named(), Some(Named::Own(SETTINGS)));
        desk.fronts.follow(None, desk.model.count(), |_| false);
        assert_eq!(desk.named(), Some(Named::App(1)));
        assert!(desk.fronts.seen.is_empty());
    }
}
