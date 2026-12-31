//! What the bar shows of the shell's own states: Hexway's indicators (the
//! microphone, the camera and the location in use, the input language), the
//! Notifications element's Quiet mode and Focus, and how much of an app's
//! call for attention the window list plays while either is on. Values
//! only: the application reads them, the bar draws them.

// -- Crate Imports --
use crate::ui::copy::ShownText;

/// One of Hexway's own indicators, in the order they close the tray group.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum IndicatorKind {
    Microphone,
    Camera,
    Location,
    Language,
}

impl IndicatorKind {
    pub const ALL: [IndicatorKind; 4] = [
        IndicatorKind::Microphone,
        IndicatorKind::Camera,
        IndicatorKind::Location,
        IndicatorKind::Language,
    ];
}

/// A device in use, as an indicator shows it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct InUseShown {
    pub kind: IndicatorKind,
    /// How many apps use it; at least one.
    pub apps: usize,
    /// Their names, only when the person asked to see them.
    pub names: Vec<ShownText>,
}

/// The input language of the window in front.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LanguageShown {
    /// Windows' short name for it, such as "FRA".
    pub letters: ShownText,
    /// Its name in Windows' display language.
    pub name: ShownText,
    /// The keyboard layout's name; empty when it is not known.
    pub layout: ShownText,
    /// What names the keyboard under the letters, such as "US", while two
    /// installed layouts share a language.
    pub keyboard: Option<ShownText>,
}

/// Every indicator that shows now.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct IndicatorsShown {
    /// The devices in use, in the indicators' order.
    pub in_use: Vec<InUseShown>,
    /// The language, while two or more keyboard layouts are installed.
    pub language: Option<LanguageShown>,
}

impl IndicatorsShown {
    /// The kinds that show, in order.
    pub fn kinds(&self) -> Vec<IndicatorKind> {
        let mut kinds: Vec<IndicatorKind> = self.in_use.iter().map(|shown| shown.kind).collect();
        if self.language.is_some() {
            kinds.push(IndicatorKind::Language);
        }
        kinds
    }

    pub fn in_use(&self, kind: IndicatorKind) -> Option<&InUseShown> {
        self.in_use.iter().find(|shown| shown.kind == kind)
    }
}

/// Quiet mode and Focus, as the bell, its card and the mark show them.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum QuietShown {
    #[default]
    Off,
    /// Quiet until a local time, as hours and minutes, or until the person
    /// turns it off.
    Quiet { until: Option<(u8, u8)> },
    /// Quiet mode by itself, while the person presents.
    Presenting,
    /// A focus session with whole minutes left, never under one.
    Focus { minutes_left: u32 },
}

/// How much of an app's call for attention the window list plays.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum AttentionShown {
    /// The held plate, the pulse and the pip.
    #[default]
    Full,
    /// Quiet mode: the plate and the pip, with no pulse.
    Still,
    /// Focus: the pip alone, and no badge.
    PipOnly,
}

impl AttentionShown {
    /// The held plate draws.
    pub fn plate(self) -> bool {
        self != AttentionShown::PipOnly
    }

    /// The pulse plays.
    pub fn pulse(self) -> bool {
        self == AttentionShown::Full
    }

    /// An app's overlay icon draws in its button's corner. Progress always
    /// draws.
    pub fn shows_badge_corner(self) -> bool {
        self != AttentionShown::PipOnly
    }
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::AttentionShown;

    #[test]
    fn quiet_mode_keeps_the_plate_still_and_focus_keeps_no_plate() {
        assert!(AttentionShown::Full.plate() && AttentionShown::Full.pulse());
        assert!(AttentionShown::Still.plate() && !AttentionShown::Still.pulse());
        assert!(!AttentionShown::PipOnly.plate() && !AttentionShown::PipOnly.pulse());
    }

    #[test]
    fn focus_alone_hides_the_badge_corner() {
        assert!(AttentionShown::Full.shows_badge_corner());
        assert!(AttentionShown::Still.shows_badge_corner());
        assert!(!AttentionShown::PipOnly.shows_badge_corner());
    }
}
