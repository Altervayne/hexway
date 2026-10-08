//! How many window buttons fit the run the fixed modules leave, and how wide
//! each is: labels shrink from 168 to 96 DIP in 4 DIP steps, the adaptive mode
//! then drops to icons, and what still does not fit goes into an overflow tile
//! at the end. A button is never cut in half: when even the overflow tile does
//! not fit, the list shows nothing and its windows stay reachable from Start.

/// The widest and narrowest labelled button.
pub(in crate::ui::bar) const LABEL_WIDEST: f32 = 168.0;
pub(in crate::ui::bar) const LABEL_NARROWEST: f32 = 96.0;

/// How buttons show, after the bar's shape has had its say.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(in crate::ui::bar) enum FitMode {
    Icons,
    Labels,
    /// Labels while they fit at their narrowest, else icons.
    Adaptive,
}

/// What the fit works from.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(in crate::ui::bar) struct FitInput {
    /// The run's length along the bar.
    pub(in crate::ui::bar) run: f32,
    pub(in crate::ui::bar) slots: usize,
    /// The gap between two buttons: 4 docked, 0 where they abut.
    pub(in crate::ui::bar) gap: f32,
    /// An icon button's length along the bar.
    pub(in crate::ui::bar) icon_main: f32,
    pub(in crate::ui::bar) mode: FitMode,
}

/// The buttons as fitted.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(in crate::ui::bar) struct Fit {
    /// Each button's length along the bar.
    pub(in crate::ui::bar) button_main: f32,
    pub(in crate::ui::bar) labelled: bool,
    /// How many slots get a button of their own.
    pub(in crate::ui::bar) visible: usize,
    /// Whether an overflow tile holds the rest.
    pub(in crate::ui::bar) overflow: bool,
}

/// Fit `input`'s slots into its run.
pub(in crate::ui::bar) fn fit(input: FitInput) -> Fit {
    let FitInput {
        run,
        slots,
        gap,
        icon_main,
        mode,
    } = input;
    let fitted = if slots == 0 {
        LABEL_WIDEST
    } else {
        ((run + gap) / slots as f32 - gap).floor()
    };
    let label_width = (fitted / 4.0).floor() * 4.0;
    let labelled = match mode {
        FitMode::Icons => false,
        FitMode::Labels => true,
        FitMode::Adaptive => fitted >= LABEL_NARROWEST,
    };
    let button_main = if labelled {
        label_width.clamp(LABEL_NARROWEST, LABEL_WIDEST)
    } else {
        icon_main
    };
    let pitch = button_main + gap;
    let all = slots as f32 * pitch - gap;
    if slots == 0 || all <= run {
        return Fit {
            button_main,
            labelled,
            visible: slots,
            overflow: false,
        };
    }
    // The overflow tile takes an icon's footprint at the end; each button
    // before it takes its pitch, the gap after it included.
    let room = run - icon_main;
    if room < 0.0 {
        return Fit {
            button_main,
            labelled,
            visible: 0,
            overflow: false,
        };
    }
    let visible = (room / pitch).floor().max(0.0) as usize;
    let visible = visible.min(slots.saturating_sub(1));
    Fit {
        button_main,
        labelled,
        visible,
        overflow: true,
    }
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::{FitInput, FitMode, LABEL_NARROWEST, LABEL_WIDEST, fit};

    fn input(run: f32, slots: usize, mode: FitMode) -> FitInput {
        FitInput {
            run,
            slots,
            gap: 4.0,
            icon_main: 40.0,
            mode,
        }
    }

    #[test]
    fn icons_fit_until_the_run_is_full_then_overflow_keeps_an_icon_tile() {
        // Docked 48 on 1920: the run 244..1660 holds 32 buttons at a 44 pitch.
        let all = fit(input(1416.0, 32, FitMode::Icons));
        assert_eq!((all.visible, all.overflow), (32, false));
        let over = fit(input(1416.0, 40, FitMode::Icons));
        assert!(over.overflow);
        assert_eq!(over.visible, 31);
        let used = over.visible as f32 * 44.0 + 40.0;
        assert!(used <= 1416.0);
    }

    #[test]
    fn labels_shrink_in_steps_of_four_between_their_bounds() {
        let wide = fit(input(2000.0, 3, FitMode::Labels));
        assert_eq!(wide.button_main, LABEL_WIDEST);
        let shrunk = fit(input(400.0, 3, FitMode::Labels));
        assert_eq!(shrunk.button_main % 4.0, 0.0);
        assert!(shrunk.button_main < LABEL_WIDEST && shrunk.button_main >= LABEL_NARROWEST);
        let floor = fit(input(400.0, 6, FitMode::Labels));
        assert_eq!(floor.button_main, LABEL_NARROWEST);
        assert!(floor.overflow);
    }

    #[test]
    fn adaptive_drops_to_icons_below_the_narrowest_label() {
        let labelled = fit(input(1000.0, 5, FitMode::Adaptive));
        assert!(labelled.labelled);
        let icons = fit(input(1000.0, 12, FitMode::Adaptive));
        assert!(!icons.labelled);
        assert_eq!(icons.button_main, 40.0);
    }

    #[test]
    fn never_half_a_tile_and_nothing_when_the_tile_itself_does_not_fit() {
        for run in [0.0, 20.0, 39.0, 41.0, 83.0, 85.0, 130.0] {
            let fitted = fit(input(run, 9, FitMode::Icons));
            let used = fitted.visible as f32 * 44.0 + if fitted.overflow { 40.0 } else { -4.0 };
            assert!(
                used <= run.max(0.0) || fitted.visible == 0 && !fitted.overflow,
                "{run}"
            );
        }
        let nothing = fit(input(30.0, 3, FitMode::Icons));
        assert_eq!((nothing.visible, nothing.overflow), (0, false));
    }

    #[test]
    fn overflow_keeps_every_button_that_fits_beside_the_tile() {
        // Two buttons (2 x 44) and the tile (40) fill a run of 128 exactly.
        let fitted = fit(input(128.0, 9, FitMode::Icons));
        assert_eq!((fitted.visible, fitted.overflow), (2, true));
        let short = fit(input(127.0, 9, FitMode::Icons));
        assert_eq!((short.visible, short.overflow), (1, true));
    }
}
