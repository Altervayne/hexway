//! `[quick_settings] icons`: which of the status cluster's icons show on the
//! bar, read as a comma list and written in Windows' order (network, volume,
//! battery) whatever order it was written in. A token this build cannot read
//! is kept where a list edit leaves it. Windows decides whether a battery
//! exists; this list only says whether its icon is wanted.

// -- Crate Imports --
use crate::config::diagnostic::{Diagnostic, DiagnosticKind};
use crate::config::ini::IniSection;
use crate::config::look::{parse_token, token_of};

/// One icon of the status cluster.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum StatusIcon {
    Network,
    Volume,
    Battery,
}

impl StatusIcon {
    /// Every icon, in the order the cluster draws them.
    pub const ALL: [StatusIcon; 3] = [StatusIcon::Network, StatusIcon::Volume, StatusIcon::Battery];

    const TOKENS: [(StatusIcon, &'static str); 3] = [
        (StatusIcon::Network, "network"),
        (StatusIcon::Volume, "volume"),
        (StatusIcon::Battery, "battery"),
    ];

    pub fn token(self) -> &'static str {
        token_of(self, &Self::TOKENS)
    }

    const fn bit(self) -> u8 {
        match self {
            StatusIcon::Network => 1 << 0,
            StatusIcon::Volume => 1 << 1,
            StatusIcon::Battery => 1 << 2,
        }
    }
}

/// A set of status icons. `none` in a file is the empty set; an absent key
/// is every icon.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct StatusIcons {
    bits: u8,
}

impl Default for StatusIcons {
    fn default() -> StatusIcons {
        StatusIcons::ALL
    }
}

impl StatusIcons {
    pub const NONE: StatusIcons = StatusIcons { bits: 0 };
    pub const ALL: StatusIcons = StatusIcons { bits: 0b111 };

    pub const fn with(self, icon: StatusIcon) -> StatusIcons {
        StatusIcons {
            bits: self.bits | icon.bit(),
        }
    }

    pub const fn without(self, icon: StatusIcon) -> StatusIcons {
        StatusIcons {
            bits: self.bits & !icon.bit(),
        }
    }

    pub fn contains(self, icon: StatusIcon) -> bool {
        self.bits & icon.bit() != 0
    }

    pub fn is_empty(self) -> bool {
        self.bits == 0
    }

    /// How many icons the set holds.
    pub fn count(self) -> usize {
        self.bits.count_ones() as usize
    }

    /// The set as written: its icons in Windows' order, then `unread`, the
    /// tokens this build cannot read; `none` when that is nothing.
    pub fn text(self, unread: &[String]) -> String {
        let tokens: Vec<&str> = StatusIcon::ALL
            .into_iter()
            .filter(|icon| self.contains(*icon))
            .map(|icon| -> &str { icon.token() })
            .chain(unread.iter().map(String::as_str))
            .collect();
        if tokens.is_empty() { "none".to_owned() } else { tokens.join(", ") }
    }

    /// The tokens of a written `icons` value this build cannot read.
    pub fn unread_tokens(raw_value: &str) -> Vec<String> {
        StatusIcons::parse(raw_value).1
    }

    /// Parse a comma list into the icons it names and the tokens that name
    /// none. Blank items are skipped, repeats count once, `none` adds nothing.
    fn parse(raw_value: &str) -> (StatusIcons, Vec<String>) {
        let mut icons = StatusIcons::NONE;
        let mut unknown = Vec::new();
        for item in raw_value.split(',').map(str::trim) {
            if item.is_empty() || item.eq_ignore_ascii_case("none") {
                continue;
            }
            match parse_token(item, &StatusIcon::TOKENS, "") {
                Ok(icon) => icons = icons.with(icon),
                Err(_) => unknown.push(item.to_owned()),
            }
        }
        (icons, unknown)
    }
}

/// Read `key` of `section` as a set of icons, reporting each token that names
/// none. An empty value counts as absent.
pub(in crate::config) fn read_status_icons(
    section: &IniSection,
    key: &str,
    diagnostics: &mut Vec<Diagnostic>,
) -> Option<StatusIcons> {
    let entry = section.entry(key).filter(|entry| !entry.value.is_empty())?;
    let (icons, unknown) = StatusIcons::parse(&entry.value);
    for token in unknown {
        diagnostics.push(Diagnostic::new(
            entry.line_number,
            DiagnosticKind::UnknownToken {
                section: section.name.clone(),
                key: entry.key.clone(),
                token,
            },
        ));
    }
    Some(icons)
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::{StatusIcon, StatusIcons};

    #[test]
    fn icons_read_in_any_order_and_write_in_windows_order_keeping_what_they_cannot_read() {
        let (icons, unknown) = StatusIcons::parse("battery, Network ,battery,, wifi_signal");
        assert!(icons.contains(StatusIcon::Network) && icons.contains(StatusIcon::Battery));
        assert!(!icons.contains(StatusIcon::Volume));
        assert_eq!(icons.count(), 2);
        assert_eq!(unknown, ["wifi_signal"]);
        assert_eq!(icons.text(&unknown), "network, battery, wifi_signal");
        assert_eq!(StatusIcons::parse("none").0, StatusIcons::NONE);
        assert_eq!(StatusIcons::NONE.text(&[]), "none");
        assert_eq!(StatusIcons::ALL.text(&[]), "network, volume, battery");
        assert_eq!(StatusIcons::default(), StatusIcons::ALL);
        assert_eq!(StatusIcons::ALL.without(StatusIcon::Volume).text(&[]), "network, battery");
        assert!(StatusIcons::NONE.is_empty() && !StatusIcons::ALL.is_empty());
    }
}
