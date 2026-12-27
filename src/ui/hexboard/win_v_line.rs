//! The welcome's choice under its words: whether Win+V opens Hexboard, ticked
//! until the person set it otherwise, with what it replaces or when it will
//! work. It changes nothing by itself: the welcome's yes carries it.

// -- Crate Imports --
use super::BoardPanel;
use super::confirms::tick_parts;
use super::draw::Scene;
use super::layout::{WELCOME_SIDE, WELCOME_TEXT_WIDTH, rect};
use super::sheets::{WELCOME_GAP, WELCOME_LINE, WELCOME_WORDS_TOP};
use crate::locale::TextKey;
use crate::render::{Error as RenderError, LogicalRect, RenderContext, TextAlignment, TextStyle};
use crate::ui::controls::{draw_checkbox, draw_focus_ring};
use crate::ui::copy::BOARD_WELCOME_WIN_V;
use crate::ui::settings::copy::WIN_V_INSTEAD;
use crate::ui::status::PanelOutcome;

const HELP_LINE: f32 = 16.0;
/// Between the choice and its focus ring.
const RING_ROOM: f32 = 3.0;

/// What the welcome offers of Win+V.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct WinVOffer {
    /// What the person chose before, if they did.
    pub chosen: Option<bool>,
    /// When it will work, where it does not now.
    pub waits: Option<TextKey>,
}

/// The choice as it shows.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct WinVLine {
    offer: WinVOffer,
    pub(super) ticked: bool,
}

/// What the keyboard is on in the welcome.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(super) enum WelcomeStop {
    #[default]
    Start,
    WinV,
    NotNow,
}

impl BoardPanel {
    /// Offer Win+V in the welcome as `offer` says; a tick changed here stays
    /// while the choice before is the same. Returns whether the panel changed.
    pub fn offer_win_v(&mut self, offer: Option<WinVOffer>) -> bool {
        let line = offer.map(|offer| {
            let kept = self.acts.win_v.filter(|line| line.offer.chosen == offer.chosen);
            WinVLine { offer, ticked: kept.map_or(offer.chosen.unwrap_or(true), |line| line.ticked) }
        });
        if line.is_none() && self.acts.welcome_at == WelcomeStop::WinV {
            self.acts.welcome_at = WelcomeStop::Start;
        }
        std::mem::replace(&mut self.acts.win_v, line) != line
    }

    /// Whether the space bar turns the welcome's choice now.
    pub fn is_on_win_v(&self) -> bool {
        self.acts.welcome_at == WelcomeStop::WinV
    }

    /// Tick the choice, or take the tick away.
    pub(super) fn turn_win_v(&mut self) -> PanelOutcome {
        if let Some(line) = self.acts.win_v.as_mut() {
            line.ticked = !line.ticked;
        }
        PanelOutcome::redraw(self.acts.win_v.is_some())
    }

    /// Move the keyboard through the welcome, from its top and around;
    /// `back` the other way.
    pub(super) fn step_welcome(&mut self, back: bool) {
        const STOPS: [WelcomeStop; 3] = [WelcomeStop::WinV, WelcomeStop::NotNow, WelcomeStop::Start];
        let stops = if self.acts.win_v.is_some() { &STOPS[..] } else { &STOPS[1..] };
        let at = stops.iter().position(|stop| *stop == self.acts.welcome_at).unwrap_or(0);
        self.acts.welcome_at = stops[(at + if back { stops.len() - 1 } else { 1 }) % stops.len()];
    }

    /// Where the choice is, both its lines, once the welcome was measured.
    pub(super) fn win_v_row(&self) -> Option<LogicalRect> {
        self.acts.win_v?;
        let top = WELCOME_WORDS_TOP + WELCOME_LINE * self.fitted.welcome.len() as f32 + WELCOME_GAP;
        let width = WELCOME_TEXT_WIDTH.min(self.size.width - WELCOME_SIDE * 2.0);
        Some(rect(WELCOME_SIDE, top, width, WELCOME_LINE + HELP_LINE))
    }

    /// The choice's second line.
    pub(super) fn win_v_help(&self) -> Option<TextKey> {
        self.acts.win_v.map(|line| line.offer.waits.unwrap_or(WIN_V_INSTEAD))
    }

    pub(super) fn draw_win_v(&self, context: &mut RenderContext<'_>, scene: Scene<'_>) -> Result<(), RenderError> {
        let (Some(line), Some(row), Some(help)) = (self.acts.win_v, self.win_v_row(), self.win_v_help()) else {
            return Ok(());
        };
        let row = scene.at(row);
        let (mark, words) = tick_parts(LogicalRect { bottom: row.top + WELCOME_LINE, ..row });
        draw_checkbox(context, scene.palette, self.style, mark, line.ticked, false)?;
        context.draw_text(self.catalog.text(BOARD_WELCOME_WIN_V), TextStyle::Body, words, scene.palette.text_primary, TextAlignment::Leading)?;
        let under = LogicalRect { top: words.bottom, bottom: row.bottom, ..words };
        context.draw_text(self.catalog.text(help), TextStyle::Caption, under, scene.palette.text_secondary, TextAlignment::Leading)?;
        let ring = LogicalRect { left: row.left - RING_ROOM, top: row.top - RING_ROOM, right: row.right + RING_ROOM, bottom: row.bottom + RING_ROOM };
        if self.is_on_win_v() { draw_focus_ring(context, scene.palette, self.style, ring, 4.0) } else { Ok(()) }
    }
}
