//! Why glass is solid, as the settings window says it. A signal Windows has
//! not answered yet is no reason: turning glass on says nothing for the
//! moment that takes, unless Windows would not say.

// -- Crate Imports --
use super::GlassSide;
use crate::platform::EffectsRefused;
use crate::render::{GlassSignal, GlassState, SolidReason};

/// Whether `reason` only stands for an answer that has not come, `refused`
/// being what Windows would not say.
fn is_awaited(reason: SolidReason, refused: EffectsRefused) -> bool {
    match reason {
        SolidReason::Unread(GlassSignal::Transparency) => refused.transparency.is_none(),
        SolidReason::Unread(GlassSignal::EffectsSupported) => refused.supported.is_none(),
        SolidReason::Unread(GlassSignal::EffectsFast) => refused.fast.is_none(),
        _ => false,
    }
}

impl GlassSide {
    /// Why glass shows as solid colour now, when there is something to say.
    pub(in crate::app::state) fn solid_said(&self) -> Option<SolidReason> {
        let Some(GlassState::Solid(reason)) = self.state else {
            return None;
        };
        let refused = self.following.as_ref().map(|following| following.effects.refused()).unwrap_or_default();
        (!is_awaited(reason, refused)).then_some(reason)
    }
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::is_awaited;
    use crate::platform::EffectsRefused;
    use crate::render::{GlassSignal, SolidReason};

    #[test]
    fn an_answer_still_to_come_is_no_reason_and_one_refused_is() {
        let refused = EffectsRefused { transparency: Some(0x8000_4005), supported: Some(1), fast: Some(1) };
        for signal in [GlassSignal::Transparency, GlassSignal::EffectsSupported, GlassSignal::EffectsFast] {
            assert!(is_awaited(SolidReason::Unread(signal), EffectsRefused::default()), "{signal:?}");
            assert!(!is_awaited(SolidReason::Unread(signal), refused), "{signal:?}");
        }
        for reason in [
            SolidReason::TransparencyOff,
            SolidReason::EnergySaver,
            SolidReason::Failed,
            SolidReason::Unread(GlassSignal::ContrastTheme),
        ] {
            assert!(!is_awaited(reason, EffectsRefused::default()), "{reason:?} is said at once");
        }
    }
}
