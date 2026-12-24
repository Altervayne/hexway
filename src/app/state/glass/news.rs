//! What each system event means for glass.

// -- Crate Imports --
use crate::platform::SystemEvent;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum GlassNews {
    /// A signal may have changed: all are read again, and what they say now
    /// decides. These come often with nothing changed.
    Signals,
    /// What kept glass away may be gone though no signal says so: all are
    /// read again, and whatever failed has every try again.
    Anew,
    /// The effects' own thread read something new, or the glass itself has
    /// something to tell.
    Effects,
    /// A frame was composed.
    Frame,
    Nothing,
}

pub(super) fn glass_news(event: SystemEvent) -> GlassNews {
    match event {
        SystemEvent::MotionSettingChanged
        | SystemEvent::ColourSetChanged
        | SystemEvent::PowerChanged
        | SystemEvent::SessionLocked => GlassNews::Signals,
        SystemEvent::Resumed | SystemEvent::SessionUnlocked | SystemEvent::DisplayChanged => GlassNews::Anew,
        SystemEvent::GlassSignalsChanged => GlassNews::Effects,
        SystemEvent::FrameComposed => GlassNews::Frame,
        _ => GlassNews::Nothing,
    }
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::{GlassNews, glass_news};
    use crate::platform::SystemEvent;

    #[test]
    fn every_change_windows_announces_for_a_signal_has_them_read_again() {
        for event in [
            SystemEvent::MotionSettingChanged,
            SystemEvent::ColourSetChanged,
            SystemEvent::PowerChanged,
            SystemEvent::SessionLocked,
        ] {
            assert_eq!(glass_news(event), GlassNews::Signals, "{event:?}");
        }
        for event in [SystemEvent::Resumed, SystemEvent::SessionUnlocked, SystemEvent::DisplayChanged] {
            assert_eq!(glass_news(event), GlassNews::Anew, "{event:?}");
        }
        assert_eq!(glass_news(SystemEvent::GlassSignalsChanged), GlassNews::Effects);
        assert_eq!(glass_news(SystemEvent::FrameComposed), GlassNews::Frame);
        assert_eq!(glass_news(SystemEvent::TrayChanged), GlassNews::Nothing);
    }
}
