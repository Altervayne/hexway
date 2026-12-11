//! `[account]`: the name and picture Start shows for the person in place of
//! the Windows account's. Both files read it the same way; `config.ini` can
//! set and lock each key. Anonymity fails closed: the first usable value, in
//! `config.ini` then `settings.ini`, shows; a value Hexway cannot use, a
//! section set aside, or a `settings.ini` that failed to load withholds the
//! identity (no name, the glyph) rather than showing the Windows account;
//! only when every file is silent does the Windows account show. No report
//! ever echoes a value of this section.

// -- Crate Imports --
use super::account_layout::{AccountLayout, NotchSize};
use super::alias::normalize_alias;
use crate::config::diagnostic::{Diagnostic, DiagnosticKind};
use crate::config::ini::{IniEntry, IniSection};
use crate::config::start::{TileIcon, parse_focus, parse_icon, parse_percent};
use crate::config::values::report_unknown_keys;

pub(in crate::config) const SECTION_ACCOUNT: &str = "account";
pub(in crate::config) const KEY_ALIAS: &str = "alias";
pub(in crate::config) const KEY_PICTURE: &str = "picture";
pub(in crate::config) const KEY_PICTURE_FOCUS: &str = "picture_focus";
pub(in crate::config) const KEY_PICTURE_ZOOM: &str = "picture_zoom";
pub(in crate::config) const KEY_LAYOUT: &str = "layout";
pub(in crate::config) const KEY_NOTCH_SIZE: &str = "notch_size";

const ACCOUNT_KEYS: &[&str] = &[KEY_ALIAS, KEY_PICTURE, KEY_PICTURE_FOCUS, KEY_PICTURE_ZOOM, KEY_LAYOUT, KEY_NOTCH_SIZE];

/// A value one file holds: one Hexway can show, or one it cannot.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Held<Value> {
    Usable(Value),
    Unusable,
}

/// What one file says about the account. An absent key leaves its field
/// `None`.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct AccountLayer {
    pub alias: Option<Held<String>>,
    pub picture: Option<Held<TileIcon>>,
    /// Where a picture centres, in percent across and down.
    pub focus: Option<(u16, u16)>,
    /// How far a picture zooms, in percent: 100 to 400.
    pub zoom: Option<u16>,
    /// How Start's head shows the person.
    pub layout: Option<AccountLayout>,
    /// How large the notch's picture is.
    pub notch_size: Option<NotchSize>,
    /// The section was set aside, or the file could not be read: what it says
    /// is not known.
    pub faulted: bool,
}

/// What shows: the person's own, the Windows account's, or nothing.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Shown<Value> {
    Own(Value),
    Windows,
    Withheld,
}

/// The person's own picture with its crop.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AccountPicture {
    pub icon: TileIcon,
    pub focus: (u16, u16),
    pub zoom: u16,
}

/// The account as it resolves.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct EffectiveAccount {
    pub name: Shown<String>,
    pub picture: Shown<AccountPicture>,
    /// Never withheld: a layout shows nothing about the person.
    pub layout: AccountLayout,
    /// Never withheld, as the layout.
    pub notch_size: NotchSize,
}

impl Default for EffectiveAccount {
    fn default() -> EffectiveAccount {
        EffectiveAccount {
            name: Shown::Windows,
            picture: Shown::Windows,
            layout: AccountLayout::Compact,
            notch_size: NotchSize::Medium,
        }
    }
}

impl EffectiveAccount {
    /// `config.ini`'s layer over `settings.ini`'s.
    pub(in crate::config) fn layered(config: &AccountLayer, settings: &AccountLayer) -> EffectiveAccount {
        let faulted = config.faulted || settings.faulted;
        let picture = match shown([&config.picture, &settings.picture], faulted) {
            Shown::Own(icon) => Shown::Own(AccountPicture {
                icon,
                focus: config.focus.or(settings.focus).unwrap_or((50, 50)),
                zoom: config.zoom.or(settings.zoom).unwrap_or(100),
            }),
            Shown::Windows => Shown::Windows,
            Shown::Withheld => Shown::Withheld,
        };
        EffectiveAccount {
            name: shown([&config.alias, &settings.alias], faulted),
            picture,
            layout: config.layout.or(settings.layout).unwrap_or_default(),
            notch_size: config.notch_size.or(settings.notch_size).unwrap_or_default(),
        }
    }
}

/// The first usable value of `layers`, in order; withheld when none is usable
/// but one said something, or what one says is not known.
fn shown<Value: Clone>(layers: [&Option<Held<Value>>; 2], faulted: bool) -> Shown<Value> {
    if let Some(value) = layers.iter().find_map(|layer| match layer {
        Some(Held::Usable(value)) => Some(value.clone()),
        _ => None,
    }) {
        return Shown::Own(value);
    }
    if faulted || layers.iter().any(|layer| layer.is_some()) {
        Shown::Withheld
    } else {
        Shown::Windows
    }
}

/// The account picture's grammar: a stored picture, a glyph, or one or two
/// letters with no control character.
fn parse_account_picture(text: &str) -> Option<TileIcon> {
    match parse_icon(text)? {
        TileIcon::Letters(letters) if letters.chars().any(char::is_control) => None,
        icon => Some(icon),
    }
}

/// Read the `[account]` section into `layer`. A value Hexway cannot use is
/// reported by its key alone.
pub(in crate::config) fn read_account_section(
    section: &IniSection,
    layer: &mut AccountLayer,
    diagnostics: &mut Vec<Diagnostic>,
) {
    report_unknown_keys(section, ACCOUNT_KEYS, diagnostics);
    let mut unusable = |entry: &IniEntry, expected: &'static str, used: &'static str| {
        diagnostics.push(Diagnostic::new(
            entry.line_number,
            DiagnosticKind::UnusablePrivateValue {
                section: section.name.clone(),
                key: entry.key.clone(),
                expected,
                used,
            },
        ));
    };
    let entry = |key: &str| section.entry(key).filter(|entry| !entry.value.trim().is_empty());
    if let Some(entry) = entry(KEY_ALIAS) {
        let alias = normalize_alias(&entry.value);
        layer.alias = Some(if alias.is_empty() {
            unusable(entry, "a name Hexway can show", "no name shows");
            Held::Unusable
        } else {
            Held::Usable(alias)
        });
    }
    if let Some(entry) = entry(KEY_PICTURE) {
        layer.picture = Some(match parse_account_picture(entry.value.trim()) {
            Some(icon) => Held::Usable(icon),
            None => {
                unusable(entry, PICTURE_EXPECTED, "the default picture shows");
                Held::Unusable
            }
        });
    }
    if let Some(entry) = entry(KEY_PICTURE_FOCUS) {
        layer.focus = parse_focus(entry.value.trim());
        if layer.focus.is_none() {
            unusable(entry, "two fractions from 0 to 1, such as 0.5, 0.35", "using 0.5, 0.5");
        }
    }
    if let Some(entry) = entry(KEY_PICTURE_ZOOM) {
        layer.zoom = parse_percent(entry.value.trim()).filter(|zoom| (100..=400).contains(zoom));
        if layer.zoom.is_none() {
            unusable(entry, "a number from 1.0 to 4.0", "using 1.0");
        }
    }
    if let Some(entry) = entry(KEY_LAYOUT) {
        layer.layout = AccountLayout::parse(&entry.value);
        if layer.layout.is_none() {
            unusable(entry, AccountLayout::EXPECTED, "using compact");
        }
    }
    if let Some(entry) = entry(KEY_NOTCH_SIZE) {
        layer.notch_size = NotchSize::parse(&entry.value);
        if layer.notch_size.is_none() {
            unusable(entry, NotchSize::EXPECTED, "using medium");
        }
    }
}

const PICTURE_EXPECTED: &str = "image:<16 hex>.png, glyph:<name>, or letters:<1 or 2 characters>";
