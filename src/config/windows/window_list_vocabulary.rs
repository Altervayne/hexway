//! The words the `[window_list]` keys are written in: how buttons show,
//! whether they group by app, which windows a bar lists, and how a Wide bar's
//! tree expands. Each token matches ASCII case-insensitively and is written
//! lowercase.

// -- Crate Imports --
use crate::config::look::{parse_token, token_of};

// ##############
// # Vocabulary #
// ##############

/// How a window button shows on a horizontal bar.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum WindowButtons {
    Icons,
    Labels,
    /// Labels while they fit at their narrowest, else icons.
    Adaptive,
}

impl WindowButtons {
    const TOKENS: [(WindowButtons, &'static str); 3] = [
        (WindowButtons::Icons, "icons"),
        (WindowButtons::Labels, "labels"),
        (WindowButtons::Adaptive, "adaptive"),
    ];

    pub fn token(self) -> &'static str {
        token_of(self, &Self::TOKENS)
    }

    pub(in crate::config) fn parse(raw_value: &str) -> Result<WindowButtons, &'static str> {
        parse_token(raw_value, &Self::TOKENS, "icons, labels, or adaptive")
    }
}

/// Whether an app's windows share one button.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum WindowGrouping {
    App,
    Window,
}

impl WindowGrouping {
    const TOKENS: [(WindowGrouping, &'static str); 2] = [
        (WindowGrouping::App, "app"),
        (WindowGrouping::Window, "window"),
    ];

    pub fn token(self) -> &'static str {
        token_of(self, &Self::TOKENS)
    }

    pub(in crate::config) fn parse(raw_value: &str) -> Result<WindowGrouping, &'static str> {
        parse_token(raw_value, &Self::TOKENS, "app or window")
    }
}

/// Which windows a bar lists.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum WindowScope {
    /// The windows on the bar's own screen.
    ThisScreen,
    AllScreens,
    /// The bar's own screen's windows, and the main screen's on every bar.
    MainAndThis,
}

impl WindowScope {
    const TOKENS: [(WindowScope, &'static str); 3] = [
        (WindowScope::ThisScreen, "this_screen"),
        (WindowScope::AllScreens, "all_screens"),
        (WindowScope::MainAndThis, "main_and_this"),
    ];

    pub fn token(self) -> &'static str {
        token_of(self, &Self::TOKENS)
    }

    pub(in crate::config) fn parse(raw_value: &str) -> Result<WindowScope, &'static str> {
        parse_token(
            raw_value,
            &Self::TOKENS,
            "this_screen, all_screens, or main_and_this",
        )
    }
}

/// Where a top or bottom bar puts Start and its windows: from the bar's
/// start, or as one group on the bar's centre. Side bars always start at the
/// top and keep the value for when they come back to a top or bottom edge.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum BarAlignment {
    #[default]
    Left,
    Centred,
}

impl BarAlignment {
    // Windows says "center"; every spelling reads, the first is written.
    const TOKENS: [(BarAlignment, &'static str); 5] = [
        (BarAlignment::Left, "left"),
        (BarAlignment::Centred, "centred"),
        (BarAlignment::Centred, "centered"),
        (BarAlignment::Centred, "centre"),
        (BarAlignment::Centred, "center"),
    ];

    pub fn token(self) -> &'static str {
        token_of(self, &Self::TOKENS)
    }

    pub(in crate::config) fn parse(raw_value: &str) -> Result<BarAlignment, &'static str> {
        parse_token(raw_value, &Self::TOKENS, "left or centred")
    }
}

/// When a Wide bar shows an app's windows under it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum WindowExpand {
    Always,
    ActiveApp,
    Never,
}

impl WindowExpand {
    const TOKENS: [(WindowExpand, &'static str); 3] = [
        (WindowExpand::Always, "always"),
        (WindowExpand::ActiveApp, "active_app"),
        (WindowExpand::Never, "never"),
    ];

    pub fn token(self) -> &'static str {
        token_of(self, &Self::TOKENS)
    }

    pub(in crate::config) fn parse(raw_value: &str) -> Result<WindowExpand, &'static str> {
        parse_token(raw_value, &Self::TOKENS, "always, active_app, or never")
    }
}
