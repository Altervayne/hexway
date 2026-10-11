//! How a tile looks, as its record stores it: an icon of its own (a picture
//! by content name, one of Hexway's glyphs, or one or two letters), whether a
//! picture sits in the icon box or fills the tile, the mask an icon takes,
//! where a fill centres and how far it zooms, the plate under an icon and the
//! tile's own colour. A value that does not read falls back to its default
//! here and is reported by the icon key checks; the raw line stays in the
//! file either way. A value hidden by context (a fill on a tile too small to
//! take it) is kept, never rewritten.

// -- Crate Imports --
use crate::config::images::{image_reference, image_reference_text};
use crate::config::ini::IniSection;
use crate::config::values::non_empty_value;

/// A tile's own icon.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum TileIcon {
    /// A picture in the images folder, by its bare content name.
    Image(String),
    /// One of Hexway's glyphs, by its token.
    Glyph(String),
    Letters(String),
}

/// Whether a picture sits in the icon box or fills the tile.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum IconMode {
    #[default]
    Icon,
    Fill,
}

/// The mask a picture in the icon box takes.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum IconShape {
    #[default]
    AsIs,
    RoundedSquare,
    Hexagon,
    Circle,
}

impl IconShape {
    pub const ALL: [IconShape; 4] = [
        IconShape::AsIs,
        IconShape::RoundedSquare,
        IconShape::Hexagon,
        IconShape::Circle,
    ];

    fn token(self) -> &'static str {
        match self {
            IconShape::AsIs => "as_is",
            IconShape::RoundedSquare => "rounded_square",
            IconShape::Hexagon => "hexagon",
            IconShape::Circle => "circle",
        }
    }
}

/// Everything a tile record says about its look.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TileAppearance {
    pub icon: Option<TileIcon>,
    pub mode: IconMode,
    pub shape: IconShape,
    /// Where a fill centres, in percent of the picture across and down.
    pub focus: (u16, u16),
    /// How far a fill zooms, in percent: 100 to 400.
    pub zoom: u16,
    /// The object colour under an icon, by name or `#RRGGBB`.
    pub plate: Option<String>,
    /// The tile's own plate colour, by name or `#RRGGBB`.
    pub color: Option<String>,
    /// The icon is the one the person chose for its app everywhere, not
    /// the tile's own; never written.
    pub from_app: bool,
}

impl Default for TileAppearance {
    fn default() -> TileAppearance {
        TileAppearance {
            icon: None,
            mode: IconMode::Icon,
            shape: IconShape::AsIs,
            focus: (50, 50),
            zoom: 100,
            plate: None,
            color: None,
            from_app: false,
        }
    }
}

/// The keys an appearance is written as.
pub(in crate::config) const APPEARANCE_KEYS: [&str; 7] = [
    "icon",
    "icon_mode",
    "icon_shape",
    "image_focus",
    "image_zoom",
    "icon_plate",
    "color",
];

impl TileAppearance {
    /// What a record's keys say, each unreadable value at its default.
    pub(in crate::config) fn read(section: &IniSection) -> TileAppearance {
        let value = |key: &str| non_empty_value(section, key);
        let default = TileAppearance::default();
        TileAppearance {
            icon: value("icon").and_then(|text| parse_icon(&text)),
            mode: match value("icon_mode") {
                Some(mode) if mode.eq_ignore_ascii_case("fill") => IconMode::Fill,
                _ => IconMode::Icon,
            },
            shape: value("icon_shape")
                .and_then(|text| {
                    IconShape::ALL
                        .into_iter()
                        .find(|shape| text.eq_ignore_ascii_case(shape.token()))
                })
                .unwrap_or_default(),
            focus: value("image_focus")
                .and_then(|text| parse_focus(&text))
                .unwrap_or(default.focus),
            zoom: value("image_zoom")
                .and_then(|text| parse_percent(&text))
                .filter(|zoom| (100..=400).contains(zoom))
                .unwrap_or(default.zoom),
            plate: value("icon_plate"),
            color: value("color"),
            from_app: false,
        }
    }

    /// The keys and values a record writes for it; a default is not written.
    pub fn entries(&self) -> Vec<(&'static str, String)> {
        let mut entries = Vec::new();
        if let Some(icon) = &self.icon {
            entries.push(("icon", icon_text(icon)));
        }
        if self.mode == IconMode::Fill {
            entries.push(("icon_mode", "fill".to_owned()));
        }
        if self.shape != IconShape::AsIs {
            entries.push(("icon_shape", self.shape.token().to_owned()));
        }
        if self.focus != (50, 50) {
            let (across, down) = self.focus;
            let text = format!("{}, {}", fraction_text(across), fraction_text(down));
            entries.push(("image_focus", text));
        }
        if self.zoom != 100 {
            entries.push(("image_zoom", fraction_text(self.zoom)));
        }
        if let Some(plate) = &self.plate {
            entries.push(("icon_plate", plate.clone()));
        }
        if let Some(color) = &self.color {
            entries.push(("color", color.clone()));
        }
        entries
    }
}

pub(in crate::config) fn icon_text(icon: &TileIcon) -> String {
    match icon {
        TileIcon::Image(name) => image_reference_text(name),
        TileIcon::Glyph(token) => format!("glyph:{token}"),
        TileIcon::Letters(letters) => format!("letters:{letters}"),
    }
}

/// `image:<name>`, `glyph:<token>` or `letters:<1 or 2 characters>`.
pub(in crate::config) fn parse_icon(text: &str) -> Option<TileIcon> {
    if let Some(name) = image_reference(text) {
        return Some(TileIcon::Image(name.to_owned()));
    }
    let (kind, rest) = text.split_once(':')?;
    match kind.to_ascii_lowercase().as_str() {
        "glyph" if super::names::is_id(rest) => Some(TileIcon::Glyph(rest.to_ascii_lowercase())),
        "letters"
            if (1..=2).contains(&rest.chars().count()) && !rest.contains(char::is_whitespace) =>
        {
            Some(TileIcon::Letters(rest.to_owned()))
        }
        _ => None,
    }
}

/// `x, y` as fractions from 0 to 1, in percent.
pub(in crate::config) fn parse_focus(text: &str) -> Option<(u16, u16)> {
    let (across, down) = text.split_once(',')?;
    let across = parse_percent(across.trim()).filter(|value| *value <= 100)?;
    let down = parse_percent(down.trim()).filter(|value| *value <= 100)?;
    Some((across, down))
}

/// A number written as a fraction (`0.35`, `1.4`), in whole percent.
pub(in crate::config) fn parse_percent(text: &str) -> Option<u16> {
    let number = text
        .parse::<f32>()
        .ok()
        .filter(|number| number.is_finite())?;
    (0.0..=10.0)
        .contains(&number)
        .then(|| (number * 100.0).round() as u16)
}

/// Whole percent as the fraction a file holds: 135 is `1.35`, 50 is `0.5`.
pub(in crate::config) fn fraction_text(percent: u16) -> String {
    let text = format!("{}.{:02}", percent / 100, percent % 100);
    let trimmed = text.trim_end_matches('0');
    if trimmed.ends_with('.') {
        format!("{trimmed}0")
    } else {
        trimmed.to_owned()
    }
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::{IconMode, IconShape, TileAppearance, TileIcon, fraction_text, parse_icon};
    use crate::config::decode::decode;
    use crate::config::ini::parse;

    fn read(text: &str) -> TileAppearance {
        let decoded = decode(text.as_bytes()).unwrap();
        TileAppearance::read(&parse(&decoded, &mut Vec::new()).sections()[0])
    }

    #[test]
    fn an_appearance_reads_and_writes_back_the_same() {
        let read = read(
            "[tile.a]\nicon = image:9f3c0a17e2b4d861.png\nicon_mode = Fill\n\
             image_focus = 0.5, 0.35\nimage_zoom = 1.4\nicon_shape = circle\nicon_plate = slate\n",
        );
        assert_eq!(
            read.icon,
            Some(TileIcon::Image("9f3c0a17e2b4d861.png".to_owned()))
        );
        assert_eq!(read.mode, IconMode::Fill);
        assert_eq!(read.shape, IconShape::Circle);
        assert_eq!((read.focus, read.zoom), ((50, 35), 140));
        let entries = read.entries();
        assert!(entries.contains(&("image_focus", "0.5, 0.35".to_owned())));
        assert!(entries.contains(&("image_zoom", "1.4".to_owned())));
        assert!(entries.contains(&("icon_mode", "fill".to_owned())));
        assert_eq!(TileAppearance::default().entries(), Vec::new());
    }

    #[test]
    fn a_bad_value_reads_as_its_default_and_no_path_becomes_an_icon() {
        let read =
            read("[tile.a]\nicon = image:..\\..\\x.png\nimage_zoom = 9\nimage_focus = 2, 0\n");
        assert_eq!(read, TileAppearance::default());
        assert_eq!(parse_icon("image:C:\\x\\9f3c0a17e2b4d861.png"), None);
        assert_eq!(parse_icon("letters:Hex"), None);
    }

    #[test]
    fn fractions_are_written_short() {
        assert_eq!(fraction_text(50), "0.5");
        assert_eq!(fraction_text(135), "1.35");
        assert_eq!(fraction_text(100), "1.0");
        assert_eq!(fraction_text(0), "0.0");
    }
}
