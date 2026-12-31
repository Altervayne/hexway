//! Hexway's indicators as the bars show them: the devices in use from the
//! snapshot the indicators worker fills, and the input language of the
//! window in front. The language is read on the foreground's change, on
//! Windows' notice and on a click, and again after each until it changes
//! (`language_follow`). A switch nothing tells of, as Win+Space may be, shows
//! on the clock's next tick, within a second. A bar lays itself out again
//! only when the set of indicators changes.

// -- Std Imports --
use std::time::Duration;

// -- Crate Imports --
use super::super::AppState;
use super::super::timers::surface_timers::LANGUAGE_TIMER;
use crate::app::status::{LanguageDesk, LanguageLooks, indicators_shown, language_shown};
use crate::locale::TemplateKey;
use crate::platform::{LayoutSwitch, foreground_input_language, foreground_layout, foreign_window, switch_keyboard_layout};
use crate::ui::copy::Phrase;

/// The chip's line for a window that refuses the switch. {window}: its name.
const REFUSED_LAYOUT: TemplateKey<1> = TemplateKey::new("arranger.refused_layout", ["window"]);

impl AppState {
    /// The window in front changed, or Hexway starts: read its language.
    pub(in crate::app::state) fn follow_input_language(&mut self) {
        self.follow_language(LanguageLooks::window_changed);
    }

    /// Windows said the language changed.
    pub(in crate::app::state) fn on_language_notice(&mut self) {
        self.follow_language(LanguageLooks::noticed);
    }

    /// A read after a switch came due.
    pub(in crate::app::state) fn on_language_timer(&mut self) {
        self.host.handle().stop_timer(LANGUAGE_TIMER);
        self.follow_language(LanguageLooks::looked);
    }

    /// The clock ticked: where a language shows, look at the layout's handle
    /// alone, and read the rest only when it is another.
    pub(in crate::app::state) fn tick_input_language(&mut self) {
        let shows = self.status.language.as_ref().is_some_and(|language| language.several);
        if shows && foreground_layout() != self.status.layout {
            self.read();
        }
    }

    fn follow_language(&mut self, step: fn(&mut LanguageLooks, &mut Self)) {
        let mut looks = self.status.looks;
        step(&mut looks, self);
        self.status.looks = looks;
    }

    /// The language's indicator was clicked: the window in front is asked for
    /// the next layout. One that refuses is said on the run chip.
    pub(in crate::app::state) fn next_keyboard_layout(&mut self) {
        let LayoutSwitch::Refused(bits) = switch_keyboard_layout() else {
            return self.follow_language(LanguageLooks::clicked);
        };
        let Some(window) = foreign_window(bits) else {
            return;
        };
        let name = self.arranged_name(window);
        self.say_on_chip(name.clone(), Phrase::new(REFUSED_LAYOUT).with_phrase("window", name));
    }

    /// Hand every bar the indicators that show, repainting the ones that
    /// changed; an open card says them again.
    pub(in crate::app::state) fn refresh_bar_indicators(&mut self) {
        let language = language_shown(self.status.language.as_ref());
        let shown = indicators_shown(&self.status.shown.indicators, language);
        for bar in &mut self.bars {
            if bar.bar.set_indicators(shown.clone()) {
                bar.handle.invalidate_all();
            }
        }
        self.refresh_hover_card();
    }
}

impl LanguageDesk for AppState {
    fn read(&mut self) -> bool {
        self.status.layout = foreground_layout();
        let reading = foreground_input_language();
        if reading == self.status.language {
            return false;
        }
        self.status.language = reading;
        self.refresh_bar_indicators();
        true
    }

    fn look_after(&mut self, wait: Option<Duration>) {
        let host = self.host.handle();
        match wait {
            Some(wait) => {
                if host.start_interval_timer(LANGUAGE_TIMER, wait).is_err() {
                    eprintln!("hexway: the input language is not read again");
                }
            }
            None => host.stop_timer(LANGUAGE_TIMER),
        }
    }
}
