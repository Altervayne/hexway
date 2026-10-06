//! Which screens get a bar, and the keys each bar resolves to. One bar per
//! screen, identified by its screen: a monitor section in `config.ini` overrides
//! the effective look key by key, and a screen with no section gets a bar only
//! when it is the main screen. Whatever the files say, a bar is kept while any
//! screen is connected, so the hub is always reachable.

// -- Crate Imports --
use super::{EffectiveLook, clamp_thickness};
use crate::config::config_file::ConfigFile;
use crate::config::docking::DockEdge;
use crate::config::look::{BarForm, BarWidth};

// ################
// # Screen facts #
// ################

/// What the resolver needs to know about one connected screen, as plain facts.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ScreenFacts<'a> {
    pub device_name: &'a str,
    /// The screen that was primary when Hexway started; a screen no section
    /// names gets a bar only when it is this one.
    pub is_main: bool,
    /// The primary screen now.
    pub is_primary: bool,
}

/// One bar, every key resolved and overrides applied.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct EffectiveBar {
    /// Into the screens the bars were resolved against. The screen is the bar's
    /// identity: an edge change keeps the bar.
    pub screen_index: usize,
    pub edge: DockEdge,
    pub form: BarForm,
    /// The cross-axis size of a top or bottom bar, in DIPs.
    pub thickness_logical_pixels: f32,
    /// The size class of a left or right bar.
    pub width: BarWidth,
}

// ########
// # Bars #
// ########

/// The bars for `screens`, in screen order, and the screen given a bar because
/// every bar resolved disabled.
pub(super) fn resolve_bars(
    look: &EffectiveLook,
    config_file: &ConfigFile,
    screens: &[ScreenFacts],
) -> (Vec<EffectiveBar>, Option<usize>) {
    let bar_for = |screen_index: usize| -> EffectiveBar {
        let section = config_file.screen_section(screens[screen_index].device_name);
        EffectiveBar {
            screen_index,
            edge: section
                .and_then(|section| section.edge)
                .unwrap_or(DockEdge::DEFAULT),
            form: section
                .and_then(|section| section.form)
                .unwrap_or(look.form),
            thickness_logical_pixels: clamp_thickness(
                section
                    .and_then(|section| section.thickness_logical_pixels)
                    .unwrap_or(look.thickness_logical_pixels),
            ),
            width: section
                .and_then(|section| section.width)
                .unwrap_or(look.width),
        }
    };

    let bars: Vec<EffectiveBar> = screens
        .iter()
        .enumerate()
        .filter(|(_, screen)| {
            match config_file.screen_section(screen.device_name) {
                // A section the person wrote enables its screen unless it says
                // otherwise.
                Some(section) => section.enabled.unwrap_or(true),
                None => screen.is_main,
            }
        })
        .map(|(screen_index, _)| bar_for(screen_index))
        .collect();
    if !bars.is_empty() || screens.is_empty() {
        return (bars, None);
    }

    let kept = screens
        .iter()
        .position(|screen| screen.is_main)
        .or_else(|| screens.iter().position(|screen| screen.is_primary))
        .unwrap_or(0);
    (vec![bar_for(kept)], Some(kept))
}
