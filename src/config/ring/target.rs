//! What a ring item opens: whatever a tile does, or a hive.

// -- Crate Imports --
use crate::config::start::{TargetFault, TileTarget, ends_session, is_record_id};

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum RingTarget {
    Tile(TileTarget),
    /// A hive, by id.
    Hive(String),
}

impl RingTarget {
    /// The text `settings.ini` writes for the target, which parses back to it.
    pub fn to_text(&self) -> String {
        match self {
            RingTarget::Tile(target) => target.to_text(),
            RingTarget::Hive(id) => format!("hive.{id}"),
        }
    }

    /// Whether it is a Hexway action that ends the session, which no ring
    /// item runs.
    pub fn ends_session(&self) -> bool {
        matches!(self, RingTarget::Tile(TileTarget::Builtin(token)) if ends_session(token))
    }

    /// Parse a written target.
    pub(in crate::config) fn parse(raw_value: &str) -> Result<RingTarget, TargetFault> {
        match raw_value.trim().split_once('.') {
            Some((class, id)) if class.eq_ignore_ascii_case("hive") && is_record_id(id) => {
                Ok(RingTarget::Hive(id.to_ascii_lowercase()))
            }
            _ => TileTarget::parse(raw_value).map(RingTarget::Tile),
        }
    }
}
