//! Time zones as dates and the reader see them: rules that give the offset
//! in effect at an instant, and a provider that resolves a zone by its id and
//! names the local one. The provider is injected, so every rule is tested on
//! fixed zones; Windows' own zone data sits behind it in `platform`.

/// A zone's offsets over time.
pub trait ZoneRules {
    /// Seconds east of UTC in effect at `instant`, in seconds since 1970 UTC.
    fn offset_at(&self, instant: i64) -> i32;
}

/// Where zones come from.
pub trait ZoneProvider {
    /// The zone `id` names, as written: an IANA id or a Windows one.
    fn resolve(&self, id: &str) -> Option<Box<dyn ZoneRules>>;
    /// The zone this PC is set to now.
    fn local(&self) -> Box<dyn ZoneRules>;
}

/// A zone that never changes its offset.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct FixedOffset(pub i32);

impl ZoneRules for FixedOffset {
    fn offset_at(&self, _instant: i64) -> i32 {
        self.0
    }
}

/// The wall time `instant` shows in `rules`' zone, as seconds counted from
/// 1970 as if it were UTC.
pub fn wall_of_instant(rules: &dyn ZoneRules, instant: i64) -> i64 {
    instant + i64::from(rules.offset_at(instant))
}
