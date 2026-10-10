//! The pop-out keys a bar record or a monitor section may set: whether the
//! bar stays visible or pops out, how long the pointer rests on the edge
//! before it shows, how long it lingers after the pointer leaves, what is
//! left on the edge while it hides, whether an app wanting attention shows
//! it, and on an islands bar whether the islands show together or each on
//! its own and whether the status island stays out. Every key is optional;
//! the effective values fill each one in. A bar stays visible unless the
//! person chose otherwise.

// -- Crate Imports --
use crate::config::diagnostic::Diagnostic;
use crate::config::docking::DockEdge;
use crate::config::ini::IniSection;
use crate::config::look::{parse_token, token_of};
use crate::config::values::{clamp_reported, parse_bool, parse_milliseconds, read_value};

pub(in crate::config) const KEY_VISIBILITY: &str = "visibility";
pub(in crate::config) const KEY_REVEAL_DELAY: &str = "reveal_delay_ms";
pub(in crate::config) const KEY_HIDE_DELAY: &str = "hide_delay_ms";
pub(in crate::config) const KEY_HIDDEN_LOOK: &str = "hidden_look";
pub(in crate::config) const KEY_CORRIDOR_ON_LINE: &str = "corridor_on_line";
pub(in crate::config) const KEY_ATTENTION_REVEAL: &str = "attention_reveal";
pub(in crate::config) const KEY_ISLANDS_REVEAL: &str = "islands_reveal";
pub(in crate::config) const KEY_KEEP_STATUS_VISIBLE: &str = "keep_status_visible";

/// The ranges the delays are clamped into, in milliseconds.
const REVEAL_RANGE: (u64, u64) = (0, 2000);
const HIDE_RANGE: (u64, u64) = (250, 2000);
const HIDE_DEFAULT: u64 = 500;

/// Whether a bar reserves its band or pops out.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum BarVisibility {
    #[default]
    Always,
    PopOut,
}

impl BarVisibility {
    const TOKENS: [(BarVisibility, &'static str); 2] = [
        (BarVisibility::Always, "always"),
        (BarVisibility::PopOut, "pop_out"),
    ];

    pub fn token(self) -> &'static str {
        token_of(self, &Self::TOKENS)
    }

    fn parse(raw_value: &str) -> Result<BarVisibility, &'static str> {
        parse_token(raw_value, &Self::TOKENS, "always or pop_out")
    }
}

/// What a popped-out bar leaves on its edge while it hides.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum HiddenLook {
    #[default]
    Line,
    Nothing,
}

impl HiddenLook {
    const TOKENS: [(HiddenLook, &'static str); 2] =
        [(HiddenLook::Line, "line"), (HiddenLook::Nothing, "nothing")];

    pub fn token(self) -> &'static str {
        token_of(self, &Self::TOKENS)
    }

    fn parse(raw_value: &str) -> Result<HiddenLook, &'static str> {
        parse_token(raw_value, &Self::TOKENS, "line or nothing")
    }
}

/// How the islands of a popped-out islands bar show.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum IslandsReveal {
    /// All of them at once.
    #[default]
    Together,
    /// Each one when the pointer rests on its own stretch of the edge.
    Each,
}

impl IslandsReveal {
    const TOKENS: [(IslandsReveal, &'static str); 2] = [
        (IslandsReveal::Together, "together"),
        (IslandsReveal::Each, "each"),
    ];

    pub fn token(self) -> &'static str {
        token_of(self, &Self::TOKENS)
    }

    fn parse(raw_value: &str) -> Result<IslandsReveal, &'static str> {
        parse_token(raw_value, &Self::TOKENS, "together or each")
    }
}

/// What one layer says about popping out.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct PopOutKeys {
    pub visibility: Option<BarVisibility>,
    pub reveal_delay_ms: Option<u32>,
    pub hide_delay_ms: Option<u32>,
    pub hidden_look: Option<HiddenLook>,
    pub corridor_on_line: Option<bool>,
    pub attention_reveal: Option<bool>,
    pub islands_reveal: Option<IslandsReveal>,
    pub keep_status_visible: Option<bool>,
}

/// How a bar pops out, every key filled in.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PopOutSettings {
    pub visibility: BarVisibility,
    /// `None` rests by edge: longer on the top and right, where the caption
    /// buttons of maximized windows sit.
    pub reveal_delay_ms: Option<u32>,
    pub hide_delay_ms: u32,
    pub hidden_look: HiddenLook,
    pub corridor_on_line: bool,
    pub attention_reveal: bool,
    /// Islands bars only: they read as together and off on a docked bar.
    pub islands_reveal: IslandsReveal,
    pub keep_status_visible: bool,
}

impl PopOutKeys {
    /// The settings `self` gives, over `under`.
    pub fn over(self, under: PopOutKeys) -> PopOutSettings {
        PopOutSettings {
            visibility: self.visibility.or(under.visibility).unwrap_or_default(),
            reveal_delay_ms: self.reveal_delay_ms.or(under.reveal_delay_ms),
            hide_delay_ms: self
                .hide_delay_ms
                .or(under.hide_delay_ms)
                .unwrap_or(HIDE_DEFAULT as u32),
            hidden_look: self.hidden_look.or(under.hidden_look).unwrap_or_default(),
            corridor_on_line: self
                .corridor_on_line
                .or(under.corridor_on_line)
                .unwrap_or(true),
            attention_reveal: self
                .attention_reveal
                .or(under.attention_reveal)
                .unwrap_or(false),
            islands_reveal: self
                .islands_reveal
                .or(under.islands_reveal)
                .unwrap_or_default(),
            keep_status_visible: self
                .keep_status_visible
                .or(under.keep_status_visible)
                .unwrap_or(false),
        }
    }
}

impl PopOutSettings {
    /// How long the pointer rests on `edge` before the bar shows, in
    /// milliseconds.
    pub fn reveal_delay_on(self, edge: DockEdge) -> u32 {
        self.reveal_delay_ms.unwrap_or(match edge {
            DockEdge::Bottom | DockEdge::Left => 300,
            DockEdge::Top | DockEdge::Right => 500,
        })
    }
}

/// Read the pop-out keys of `section`; the caller reports unknown keys.
pub(in crate::config) fn read_pop_out_keys(
    section: &IniSection,
    diagnostics: &mut Vec<Diagnostic>,
) -> PopOutKeys {
    let delay = |key: &str, (minimum, maximum): (u64, u64), fallback: &str, diagnostics: &mut Vec<Diagnostic>| {
        read_value(section, key, parse_milliseconds, fallback, diagnostics).map(|(value, entry)| {
            clamp_reported(section, entry, value, minimum, maximum, diagnostics) as u32
        })
    };
    PopOutKeys {
        visibility: read_value(
            section,
            KEY_VISIBILITY,
            BarVisibility::parse,
            "always",
            diagnostics,
        )
        .map(|(visibility, _)| visibility),
        reveal_delay_ms: delay(KEY_REVEAL_DELAY, REVEAL_RANGE, "by edge", diagnostics),
        hide_delay_ms: delay(KEY_HIDE_DELAY, HIDE_RANGE, "500", diagnostics),
        hidden_look: read_value(
            section,
            KEY_HIDDEN_LOOK,
            HiddenLook::parse,
            "line",
            diagnostics,
        )
        .map(|(look, _)| look),
        corridor_on_line: read_value(section, KEY_CORRIDOR_ON_LINE, parse_bool, true, diagnostics)
            .map(|(on, _)| on),
        attention_reveal: read_value(section, KEY_ATTENTION_REVEAL, parse_bool, false, diagnostics)
            .map(|(on, _)| on),
        islands_reveal: read_value(
            section,
            KEY_ISLANDS_REVEAL,
            IslandsReveal::parse,
            "together",
            diagnostics,
        )
        .map(|(reveal, _)| reveal),
        keep_status_visible: read_value(
            section,
            KEY_KEEP_STATUS_VISIBLE,
            parse_bool,
            false,
            diagnostics,
        )
        .map(|(on, _)| on),
    }
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::{BarVisibility, HiddenLook, IslandsReveal, PopOutKeys};
    use crate::config::docking::DockEdge;
    use crate::config::store_from_text;

    #[test]
    fn a_bar_stays_visible_until_chosen_and_delays_clamp() {
        let store = store_from_text(
            "[screen.aa]\nedid_product = A0B4\n[bar.01]\nscreen = screen.aa\n\
             visibility = Pop_Out\nhide_delay_ms = 50\nreveal_delay_ms = 9000\n\
             hidden_look = nothing\nislands_reveal = Each\nkeep_status_visible = yes\n",
        );
        let keys = store.bars()[0].keys.pop_out;
        assert_eq!(keys.visibility, Some(BarVisibility::PopOut));
        assert_eq!((keys.hide_delay_ms, keys.reveal_delay_ms), (Some(250), Some(2000)));
        let settings = keys.over(PopOutKeys::default());
        assert_eq!(settings.hidden_look, HiddenLook::Nothing);
        assert!(settings.corridor_on_line && !settings.attention_reveal);
        assert_eq!(settings.islands_reveal, IslandsReveal::Each);
        assert!(settings.keep_status_visible);
        let unset = PopOutKeys::default().over(PopOutKeys::default());
        assert_eq!(unset.visibility, BarVisibility::Always);
        assert_eq!(
            (unset.reveal_delay_on(DockEdge::Bottom), unset.reveal_delay_on(DockEdge::Top)),
            (300, 500)
        );
        assert_eq!(unset.hide_delay_ms, 500);
        assert_eq!(unset.islands_reveal, IslandsReveal::Together);
        assert_eq!(
            (unset.reveal_delay_on(DockEdge::Left), unset.reveal_delay_on(DockEdge::Right)),
            (300, 500)
        );
        let own = PopOutKeys {
            visibility: Some(BarVisibility::PopOut),
            ..PopOutKeys::default()
        };
        let under = PopOutKeys {
            visibility: Some(BarVisibility::Always),
            hide_delay_ms: Some(1000),
            ..PopOutKeys::default()
        };
        let layered = own.over(under);
        assert_eq!(layered.visibility, BarVisibility::PopOut, "the layer over the one under");
        assert_eq!(layered.hide_delay_ms, 1000, "what the layer leaves, the one under says");
        assert!(!unset.keep_status_visible);
    }
}
