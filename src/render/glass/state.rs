//! Whether glass may show, as one pure answer to what Windows and the
//! compositor said. Glass needs every signal read and every one in its
//! favour; anything else is solid, with the reason a person can be told.
//! What the person or Windows chose comes before what could not be read, and
//! a failure of the glass itself comes last.

/// What glass depends on. A signal Windows would not say is `None`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct GlassFacts {
    pub contrast_theme: Option<bool>,
    /// Windows' "Transparency effects".
    pub transparency: Option<bool>,
    pub energy_saver: Option<bool>,
    pub remote_session: Option<bool>,
    /// Hexway draws with no graphics card.
    pub software_renderer: bool,
    pub effects_supported: Option<bool>,
    pub effects_fast: Option<bool>,
    /// The glass could not be made (`GlassStudio::has_failed`).
    pub failed: bool,
}

/// A signal that could not be read.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum GlassSignal {
    ContrastTheme,
    Transparency,
    EnergySaver,
    RemoteSession,
    EffectsSupported,
    EffectsFast,
}

/// Why a window is solid.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SolidReason {
    ContrastTheme,
    TransparencyOff,
    EnergySaver,
    RemoteSession,
    SoftwareRenderer,
    EffectsUnsupported,
    EffectsSlow,
    /// Windows has not said, or would not.
    Unread(GlassSignal),
    /// The glass could not be made.
    Failed,
}

/// Glass, or solid and why.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum GlassState {
    Glass,
    Solid(SolidReason),
}

impl GlassState {
    /// What `facts` call for.
    pub fn of(facts: &GlassFacts) -> GlassState {
        let against = [
            (facts.contrast_theme == Some(true), SolidReason::ContrastTheme),
            (facts.transparency == Some(false), SolidReason::TransparencyOff),
            (facts.energy_saver == Some(true), SolidReason::EnergySaver),
            (facts.remote_session == Some(true), SolidReason::RemoteSession),
            (facts.software_renderer, SolidReason::SoftwareRenderer),
            (facts.effects_supported == Some(false), SolidReason::EffectsUnsupported),
            (facts.effects_fast == Some(false), SolidReason::EffectsSlow),
            (facts.contrast_theme.is_none(), SolidReason::Unread(GlassSignal::ContrastTheme)),
            (facts.transparency.is_none(), SolidReason::Unread(GlassSignal::Transparency)),
            (facts.energy_saver.is_none(), SolidReason::Unread(GlassSignal::EnergySaver)),
            (facts.remote_session.is_none(), SolidReason::Unread(GlassSignal::RemoteSession)),
            (facts.effects_supported.is_none(), SolidReason::Unread(GlassSignal::EffectsSupported)),
            (facts.effects_fast.is_none(), SolidReason::Unread(GlassSignal::EffectsFast)),
            (facts.failed, SolidReason::Failed),
        ];
        against.into_iter().find_map(|(holds, why)| holds.then_some(GlassState::Solid(why))).unwrap_or(GlassState::Glass)
    }
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::{GlassFacts, GlassSignal, GlassState, SolidReason};

    const SAID: [Option<bool>; 3] = [Some(false), Some(true), None];

    /// Every combination of what Windows says, says not, or will not say.
    fn every_combination() -> Vec<GlassFacts> {
        let mut every = Vec::new();
        for index in 0..3_usize.pow(6) {
            let said = |place: u32| SAID[index / 3_usize.pow(place) % 3];
            for (software_renderer, failed) in [(false, false), (false, true), (true, false), (true, true)] {
                every.push(GlassFacts {
                    contrast_theme: said(0),
                    transparency: said(1),
                    energy_saver: said(2),
                    remote_session: said(3),
                    effects_supported: said(4),
                    effects_fast: said(5),
                    software_renderer,
                    failed,
                });
            }
        }
        every
    }

    const FINE: GlassFacts = GlassFacts {
        contrast_theme: Some(false),
        transparency: Some(true),
        energy_saver: Some(false),
        remote_session: Some(false),
        software_renderer: false,
        effects_supported: Some(true),
        effects_fast: Some(true),
        failed: false,
    };

    /// Whether `reason` is true of `facts`.
    fn holds(reason: SolidReason, facts: &GlassFacts) -> bool {
        match reason {
            SolidReason::ContrastTheme => facts.contrast_theme == Some(true),
            SolidReason::TransparencyOff => facts.transparency == Some(false),
            SolidReason::EnergySaver => facts.energy_saver == Some(true),
            SolidReason::RemoteSession => facts.remote_session == Some(true),
            SolidReason::SoftwareRenderer => facts.software_renderer,
            SolidReason::EffectsUnsupported => facts.effects_supported == Some(false),
            SolidReason::EffectsSlow => facts.effects_fast == Some(false),
            SolidReason::Unread(signal) => match signal {
                GlassSignal::ContrastTheme => facts.contrast_theme.is_none(),
                GlassSignal::Transparency => facts.transparency.is_none(),
                GlassSignal::EnergySaver => facts.energy_saver.is_none(),
                GlassSignal::RemoteSession => facts.remote_session.is_none(),
                GlassSignal::EffectsSupported => facts.effects_supported.is_none(),
                GlassSignal::EffectsFast => facts.effects_fast.is_none(),
            },
            SolidReason::Failed => facts.failed,
        }
    }

    #[test]
    fn over_every_combination_one_alone_is_glass_and_every_other_gives_a_reason_that_is_true() {
        let every = every_combination();
        assert_eq!(every.len(), 2916);
        let mut glass = 0;
        for facts in &every {
            match GlassState::of(facts) {
                GlassState::Glass => {
                    glass += 1;
                    assert_eq!(*facts, FINE);
                }
                GlassState::Solid(reason) => {
                    assert_ne!(*facts, FINE);
                    assert!(holds(reason, facts), "{reason:?} is not true of {facts:?}");
                }
            }
        }
        assert_eq!(glass, 1);
    }

    #[test]
    fn a_reason_is_never_given_while_one_that_comes_before_it_holds() {
        use GlassSignal as Signal;
        let order = [
            SolidReason::ContrastTheme,
            SolidReason::TransparencyOff,
            SolidReason::EnergySaver,
            SolidReason::RemoteSession,
            SolidReason::SoftwareRenderer,
            SolidReason::EffectsUnsupported,
            SolidReason::EffectsSlow,
            SolidReason::Unread(Signal::ContrastTheme),
            SolidReason::Unread(Signal::Transparency),
            SolidReason::Unread(Signal::EnergySaver),
            SolidReason::Unread(Signal::RemoteSession),
            SolidReason::Unread(Signal::EffectsSupported),
            SolidReason::Unread(Signal::EffectsFast),
            SolidReason::Failed,
        ];
        let mut given = [false; 14];
        for facts in every_combination() {
            let first = order.iter().position(|reason| holds(*reason, &facts));
            let expected = first.map_or(GlassState::Glass, |index| GlassState::Solid(order[index]));
            assert_eq!(GlassState::of(&facts), expected, "{facts:?}");
            if let Some(index) = first {
                given[index] = true;
            }
        }
        assert_eq!(given, [true; 14], "every reason can be the one given");
    }
}
