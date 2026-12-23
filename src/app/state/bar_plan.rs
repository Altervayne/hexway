//! Which bars the connected screens should have: a pure plan from the bars that
//! exist, the screens connected now, and the bars the settings resolve to. A
//! bar is its screen and its part of it, so a bar whose screen still wants
//! that part is kept with its new keys, whatever its edge was; only a screen
//! that lost its bar or its monitor, or went to or from two bars, drops one.
//! A bar never moves to another physical screen: when the device name it was
//! built for now names another monitor (a docking station renumbered them),
//! it is removed and a new one is built on its own screen. Startup plans from
//! no bars, so startup, a display change, and a settings change share one
//! path.

// -- Crate Imports --
use super::screens::KnownScreen;
use crate::config::{BarPart, ConnectedScreen, EffectiveBar};

// ############
// # Bar plan #
// ############

/// An existing bar, as the plan sees it.
pub(super) struct ExistingBar<'bar> {
    pub(super) monitor_device_name: &'bar str,
    /// The clues of the screen it was built on.
    pub(super) clues: &'bar ConnectedScreen,
    pub(super) part: BarPart,
}

/// What becomes of one existing bar.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) enum BarFate {
    /// The bar stays on the monitor at this index, taking these keys: re-docked
    /// when its edge or band changed, re-styled when its form did.
    Keep {
        monitor_index: usize,
        bar: EffectiveBar,
    },
    /// The bar goes: its monitor is gone, its screen no longer has a bar of
    /// its part, or its device name now names another screen.
    Remove,
}

/// The plan: one fate per existing bar, in the same order, then the bars to
/// build. A fate per position, rather than a list of indices to remove, means
/// applying it never shifts the index of a bar not yet visited.
#[derive(Debug, Default, PartialEq)]
pub(super) struct BarPlan {
    pub(super) existing: Vec<BarFate>,
    pub(super) add: Vec<EffectiveBar>,
}

/// Plan the bars for `screens`, given `bars` resolved against those same
/// screens. Existing bars match their screen by device name, ignoring case,
/// and only while it is still the same screen; a second bar for one part of a
/// screen is removed.
pub(super) fn plan_bars(
    existing: &[ExistingBar],
    screens: &[KnownScreen],
    bars: &[EffectiveBar],
) -> BarPlan {
    let mut plan = BarPlan::default();
    let mut kept: Vec<(usize, BarPart)> = Vec::with_capacity(existing.len());
    for existing_bar in existing {
        let wanted = screen_of(existing_bar.monitor_device_name, existing_bar.clues, screens)
            .map(|index| (index, existing_bar.part))
            .filter(|key| !kept.contains(key))
            .and_then(|key| bars.iter().find(|bar| (bar.screen_index, bar.part) == key));
        let fate = match wanted {
            Some(bar) => {
                kept.push((bar.screen_index, bar.part));
                BarFate::Keep {
                    monitor_index: bar.screen_index,
                    bar: *bar,
                }
            }
            None => BarFate::Remove,
        };
        plan.existing.push(fate);
    }

    plan.add = bars
        .iter()
        .filter(|bar| bar.screen_index < screens.len() && !kept.contains(&(bar.screen_index, bar.part)))
        .copied()
        .collect();
    plan
}

/// The place among `screens` of the one a bar was built on: `device_name`,
/// while it is still the screen of `clues`.
pub(super) fn screen_of(device_name: &str, clues: &ConnectedScreen, screens: &[KnownScreen]) -> Option<usize> {
    screens.iter().position(|screen| {
        screen.monitor.device_name.eq_ignore_ascii_case(device_name) && same_screen(&screen.clues, clues)
    })
}

/// Whether two sets of clues can be the same physical screen: the device
/// interface path decides when both give one, else the EDID maker, product
/// and serial; clues that say nothing never part them.
pub(super) fn same_screen(first: &ConnectedScreen, second: &ConnectedScreen) -> bool {
    if let (Some(first), Some(second)) = (&first.device_path, &second.device_path) {
        return first.eq_ignore_ascii_case(second);
    }
    if first.product.is_some() && second.product.is_some() {
        return first.manufacturer == second.manufacturer
            && first.product == second.product
            && first.serial_number == second.serial_number
            && first.serial_text == second.serial_text;
    }
    true
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::same_screen;
    use crate::config::ConnectedScreen;

    fn path(path: &str) -> ConnectedScreen {
        ConnectedScreen {
            device_path: Some(path.to_owned()),
            ..ConnectedScreen::default()
        }
    }

    #[test]
    fn clues_that_say_nothing_never_part_a_bar_from_its_screen() {
        assert!(same_screen(&ConnectedScreen::default(), &path("dell")));
        let edid = |serial| ConnectedScreen {
            manufacturer: Some("DEL".to_owned()),
            product: Some("A0B4".to_owned()),
            serial_number: Some(serial),
            ..ConnectedScreen::default()
        };
        assert!(same_screen(&edid(1), &edid(1)));
        assert!(!same_screen(&edid(1), &edid(2)));
        assert!(!same_screen(&path("dell"), &path("lg")));
        assert!(same_screen(&path("DELL"), &path("dell")));
    }
}
