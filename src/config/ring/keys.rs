//! `[quick_ring]`: the mouse side button that opens the ring, the shape of
//! its items and its size. No preset sets them.

// -- Crate Imports --
use crate::config::diagnostic::Diagnostic;
use crate::config::ini::IniSection;
use crate::config::look::{LayerSource, parse_token, token_of};
use crate::config::values::{read_value, report_unknown_keys};
use crate::ring::Shape;

pub(in crate::config) const SECTION_QUICK_RING: &str = "quick_ring";
pub(in crate::config) const KEY_SIDE_BUTTON: &str = "side_button";
pub(in crate::config) const KEY_RING_SHAPE: &str = "shape";
pub(in crate::config) const KEY_RING_SIZE: &str = "size";

// ##########
// # Values #
// ##########

/// The mouse side button that opens the ring.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum SideButton {
    #[default]
    Off,
    Back,
    Forward,
}

impl SideButton {
    const TOKENS: [(SideButton, &'static str); 3] =
        [(SideButton::Off, "off"), (SideButton::Back, "back"), (SideButton::Forward, "forward")];

    pub fn token(self) -> &'static str {
        token_of(self, &Self::TOKENS)
    }

    fn parse(raw_value: &str) -> Result<SideButton, &'static str> {
        parse_token(raw_value, &Self::TOKENS, "off, back, or forward")
    }
}

const SHAPE_TOKENS: [(Shape, &str); 2] = [(Shape::Comb, "comb"), (Shape::Signposts, "signposts")];

pub(in crate::config) fn shape_token(shape: Shape) -> &'static str {
    token_of(shape, &SHAPE_TOKENS)
}

fn parse_shape(raw_value: &str) -> Result<Shape, &'static str> {
    parse_token(raw_value, &SHAPE_TOKENS, "comb or signposts")
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum RingSize {
    Small,
    #[default]
    Medium,
    Large,
}

impl RingSize {
    const TOKENS: [(RingSize, &'static str); 3] =
        [(RingSize::Small, "small"), (RingSize::Medium, "medium"), (RingSize::Large, "large")];

    pub fn token(self) -> &'static str {
        token_of(self, &Self::TOKENS)
    }

    /// What the ring's units are multiplied by, on top of the screen's scale.
    pub fn scale(self) -> f64 {
        match self {
            RingSize::Small => 0.85,
            RingSize::Medium => 1.0,
            RingSize::Large => 1.2,
        }
    }

    fn parse(raw_value: &str) -> Result<RingSize, &'static str> {
        parse_token(raw_value, &Self::TOKENS, "small, medium, or large")
    }
}

/// What one file says under `[quick_ring]`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct RingLayer {
    pub side_button: Option<SideButton>,
    pub(crate) shape: Option<Shape>,
    pub size: Option<RingSize>,
}

/// The `[quick_ring]` keys as they apply.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct EffectiveRing {
    pub side_button: SideButton,
    pub(crate) shape: Shape,
    pub size: RingSize,
}

impl EffectiveRing {
    /// `config.ini`'s keys over `settings.ini`'s over the defaults.
    pub(in crate::config) fn layered(config: &RingLayer, settings: &RingLayer) -> EffectiveRing {
        EffectiveRing {
            side_button: config.side_button.or(settings.side_button).unwrap_or_default(),
            shape: config.shape.or(settings.shape).unwrap_or_default(),
            size: config.size.or(settings.size).unwrap_or_default(),
        }
    }
}

// ###########
// # Section #
// ###########

/// Read the `[quick_ring]` section into a layer, reporting unknown keys and
/// invalid values.
pub(in crate::config) fn read_ring_section(
    section: &IniSection,
    source: LayerSource,
    layer: &mut RingLayer,
    diagnostics: &mut Vec<Diagnostic>,
) {
    report_unknown_keys(section, &[KEY_SIDE_BUTTON, KEY_RING_SHAPE, KEY_RING_SIZE], diagnostics);
    let fallback = |default: &str| match source {
        LayerSource::ConfigFile => format!("settings.ini or {default}"),
        LayerSource::SettingsFile => default.to_owned(),
    };
    layer.side_button = read_value(section, KEY_SIDE_BUTTON, SideButton::parse, fallback("off"), diagnostics)
        .map(|(value, _)| value);
    layer.shape =
        read_value(section, KEY_RING_SHAPE, parse_shape, fallback("comb"), diagnostics).map(|(value, _)| value);
    layer.size =
        read_value(section, KEY_RING_SIZE, RingSize::parse, fallback("medium"), diagnostics).map(|(value, _)| value);
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::{EffectiveRing, RingSize, SideButton};
    use crate::config::{ConfigFile, Edit, ScreenFacts, SettingKey, reload_config_file, resolve, store_from_text};
    use crate::ring::Shape;

    fn resolved(settings: &str, config: &str) -> (EffectiveRing, bool) {
        let store = store_from_text(settings);
        let config: ConfigFile = reload_config_file(Some(config.as_bytes())).expect("the file reads");
        let screen = [ScreenFacts { device_name: r"\\.\DISPLAY1", is_main: true, is_primary: true, bar: None }];
        let settings = resolve(store.look(), &config, &screen, crate::config::ThemeRules::UNCHECKED).settings;
        (settings.ring, settings.is_locked(SettingKey::RingSize))
    }

    #[test]
    fn the_keys_layer_over_their_defaults_and_config_ini_locks_them() {
        assert_eq!(resolved("", "").0, EffectiveRing::default());
        let scales = [RingSize::Small, RingSize::Medium, RingSize::Large].map(RingSize::scale);
        assert_eq!(scales, [0.85, 1.0, 1.2]);
        let written = "[quick_ring]\nside_button = Back\nshape = signposts\nsize = small\n";
        let (ring, locked) = resolved(written, "");
        assert_eq!(
            (ring.side_button, ring.shape, ring.size, locked),
            (SideButton::Back, Shape::Signposts, RingSize::Small, false)
        );
        let (ring, locked) = resolved(written, "[quick_ring]\nsize = large\n");
        assert_eq!((ring.size, ring.shape, locked), (RingSize::Large, Shape::Signposts, true));
    }

    #[test]
    fn an_unknown_value_falls_back_to_the_next_layer() {
        let bad = "[quick_ring]\nside_button = middle\nshape = pie\nsize = huge\n";
        assert_eq!(resolved(bad, "").0, EffectiveRing::default());
        assert_eq!(resolved("[quick_ring]\nsize = small\n", bad).0.size, RingSize::Small);
    }

    #[test]
    fn each_edit_writes_its_key_and_reads_back_and_unknown_keys_stay() {
        let edits = [
            Edit::RingSideButton(SideButton::Forward),
            Edit::RingShape(Shape::Signposts),
            Edit::RingSize(RingSize::Large),
        ];
        let mut store = store_from_text("[quick_ring]\nlater = kept\n");
        for edit in edits {
            store = store.with_operations(&edit.operations()).expect("applies").0;
        }
        let layer = store.look().ring;
        assert_eq!(
            (layer.side_button, layer.shape, layer.size),
            (Some(SideButton::Forward), Some(Shape::Signposts), Some(RingSize::Large))
        );
        assert!(store.line_texts().iter().any(|line| line == "later = kept"));
    }
}
