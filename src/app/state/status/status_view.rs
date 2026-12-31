//! The snapshot shown: when a worker signals, the UI thread takes the newest
//! snapshot, notes which sessions play and what the radios report, and hands
//! each bar what its status elements draw, repainting only a bar whose
//! elements changed; the open panel takes its feed again. Players and apps
//! are named here, from the installed apps and the windows on the bar, never
//! from what plays. The clock's tick lets a paused player's stay run out,
//! moves a progress line by a whole DIP when it would (never with motion
//! off), and moves the radio tiles' waits and the guard's countdown on.

// -- Std Imports --
use std::time::Instant;

// -- Crate Imports --
use super::super::AppState;
use crate::app::status::{
    BarShows, MixerSession, bar_session, bar_status, media_shown, newer_than, player_matches, player_name,
};
use crate::app::windows::identity::program_path;
use crate::config::{BarModule, BarWidth};
use crate::render::DpiScale;
use crate::ui::copy::ShownText;
use crate::ui::{IconOf, MediaFeed, MixerFeed, MixerLine, Playback, QuickSettingsFeed, StatusPanel};

impl AppState {
    /// A worker changed the snapshot: take it and show what changed.
    pub(in crate::app::state) fn on_status_changed(&mut self) {
        let Some(snapshot) = newer_than(&self.status.slot, self.status.shown.generation) else {
            return;
        };
        self.status.shown = snapshot;
        self.observe_radios();
        let sessions: Vec<(u64, Playback)> = self
            .status
            .shown
            .media
            .sessions()
            .iter()
            .map(|session| (session.token, session.playback))
            .collect();
        let now = self.status.clock();
        self.status.linger.observe(&sessions, now);
        self.refresh_bar_status();
        self.refresh_status_feed();
        self.refresh_volume_chip();
    }

    /// The session the bars' media controls show.
    pub(super) fn chip_session(&self) -> Option<u64> {
        let media = &self.status.shown.media;
        let settings = &self.settings.effective.media;
        let hidden = |token| media.session(token).is_some_and(|session| settings.hides(session.app_id.as_str()));
        bar_session(media.current(), &self.status.linger, settings.linger, hidden, self.status.clock())
    }

    /// Hand every bar what its status elements show, repainting the ones
    /// that changed, and ask for the pictures they want.
    pub(in crate::app::state) fn refresh_bar_status(&mut self) {
        let chip = self.chip_session();
        let naming = |app_id: &str| self.name_player(app_id);
        let statuses: Vec<_> = self
            .bars
            .iter()
            .map(|bar| {
                let shows = BarShows {
                    quick_settings: bar.spec.lineup.contains(BarModule::QuickSettings),
                    media: bar.spec.lineup.contains(BarModule::Media),
                    words: !bar.spec.edge.is_horizontal() && bar.spec.width == BarWidth::Wide,
                };
                bar_status(&self.status.shown, shows, chip, &naming)
            })
            .collect();
        let mut heard = false;
        for (bar, status) in self.bars.iter_mut().zip(statuses) {
            heard |= bar.bar.set_heard_volume(self.status.shown.sound.volume);
            let sound = bar.bar.set_sound(status.volume, status.device);
            if bar.bar.set_media(status.media) | sound {
                bar.handle.invalidate_all();
            }
        }
        self.refresh_bar_connection();
        self.refresh_bar_indicators();
        if heard {
            self.refresh_hover_card();
        }
        for index in 0..self.bars.len() {
            self.request_bar_images(index);
        }
    }

    /// Ask for the pictures bar `index`'s status elements want.
    pub(in crate::app::state) fn request_bar_images(&mut self, index: usize) {
        let Some(bar) = self.bars.get(index) else {
            return;
        };
        let wanted = bar.bar.wanted_status_images(DpiScale::from_dots_per_inch(bar.dpi));
        self.request_status_images(wanted);
    }

    /// The open quick settings or media panel takes its feed again.
    pub(in crate::app::state) fn refresh_status_feed(&mut self) {
        if !self.status_flyout.visible {
            return;
        }
        let qs = matches!(self.status_flyout.panel, Some(StatusPanel::QuickSettings(_))).then(|| self.quick_settings_feed());
        let media = matches!(self.status_flyout.panel, Some(StatusPanel::Media(_))).then(|| self.media_feed());
        match self.status_flyout.panel.as_mut() {
            Some(StatusPanel::QuickSettings(panel)) => panel.set_feed(qs.unwrap_or_default()),
            Some(StatusPanel::Media(panel)) => panel.set_feed(media.unwrap_or_default(), Instant::now()),
            _ => return,
        }
        self.request_panel_images();
        self.place_and_draw_status();
    }

    /// Ask for the pictures the open panel wants.
    pub(super) fn request_panel_images(&mut self) {
        let scale = DpiScale::from_dots_per_inch(self.status_flyout.handle.dpi());
        let wanted = match &self.status_flyout.panel {
            Some(StatusPanel::QuickSettings(panel)) => panel.wanted_images(scale),
            Some(StatusPanel::Media(panel)) => panel.wanted_images(scale),
            _ => Vec::new(),
        };
        self.request_status_images(wanted);
    }

    /// What the quick settings panel shows now.
    pub(super) fn quick_settings_feed(&self) -> QuickSettingsFeed {
        let sound = &self.status.shown.sound;
        let media = &self.status.shown.media;
        let naming = |app_id: &str| self.name_player(app_id);
        let current = media.current().and_then(|token| media.session(token)).or(media.sessions().first());
        let mixer = match (self.settings.effective.quick_settings.mixer, self.status.mixer_wanted, &sound.mixer) {
            (false, ..) => MixerFeed::Off,
            (true, false, _) => MixerFeed::Closed,
            (true, true, sessions) => {
                let mut lines: Vec<MixerLine> = sessions.iter().flatten().map(|session| self.mixer_line(session)).collect();
                lines.sort_by_key(|line| line.system);
                MixerFeed::Open(lines)
            }
        };
        let (radios, strip) = self.radio_feed();
        let (network, rates, power) = self.connection_feed();
        let (quiet, focus) = self.calm_tiles();
        QuickSettingsFeed {
            volume: sound.volume,
            device: sound.device.clone(),
            kind: sound.kind,
            settable: sound.settable,
            media: current.map(|session| media_shown(session, &naming)),
            mixer,
            network,
            rates,
            radios,
            strip,
            power,
            quiet,
            focus,
        }
    }

    /// What the media panel shows now.
    pub(super) fn media_feed(&self) -> MediaFeed {
        let media = &self.status.shown.media;
        let naming = |app_id: &str| self.name_player(app_id);
        MediaFeed {
            current: media.current(),
            sessions: media.sessions().iter().map(|session| media_shown(session, &naming)).collect(),
        }
    }

    /// A player's name and icon, by its app id: the installed app's, else
    /// the app of a window that is the player's, else the app id's last part.
    pub(in crate::app::state) fn name_player(&self, app_id: &str) -> (ShownText, Option<IconOf>) {
        let installed = self.apps.list().iter().find(|app| {
            app.app_user_model_id.as_deref().is_some_and(|id| id.eq_ignore_ascii_case(app_id))
        });
        if let Some(app) = installed {
            return (ShownText::clean(&app.display_name), Some(IconOf::App(app.parsing_name.clone())));
        }
        let window = self.windows.model.entries().iter().find(|entry| {
            let window_app = entry.identity.as_ref().and_then(|identity| identity.app_user_model_id.as_deref());
            player_matches(app_id, window_app, program_path(entry))
        });
        match window {
            Some(entry) => match self.windows.lookup.app_of(entry) {
                Some(app) => (ShownText::clean(&app.display_name), Some(IconOf::App(app.parsing_name.clone()))),
                None => {
                    let program = program_path(entry);
                    (ShownText::clean(&self.windows.lookup.window_name(entry)), Some(IconOf::Path(program.to_owned())))
                }
            },
            None => (ShownText::clean(&player_name(app_id)), None),
        }
    }

    /// A mixer session as its row shows it: named for its window's app, else
    /// its program.
    fn mixer_line(&self, session: &MixerSession) -> MixerLine {
        let entry = self
            .windows
            .model
            .entries()
            .iter()
            .find(|entry| entry.window().process_id() == session.process_id);
        let app = entry.and_then(|entry| self.windows.lookup.app_of(entry));
        let (name, icon) = match app {
            Some(app) => (app.display_name.clone(), Some(IconOf::App(app.parsing_name.clone()))),
            None if !session.program.is_empty() => {
                (self.windows.lookup.program_name(&session.program), Some(IconOf::Path(session.program.clone())))
            }
            None => (String::new(), None),
        };
        MixerLine {
            key: session.key,
            name: ShownText::clean(&name),
            icon,
            system: session.system,
            level: session.level,
            muted: session.muted,
            ended: !session.active && !session.system,
            settable: session.settable,
        }
    }

    /// The clock ticked: a paused player's stay may be over, a progress line
    /// may move a DIP, and the media panel's elapsed time a second.
    pub(in crate::app::state) fn tick_status(&mut self) {
        self.tick_input_language();
        self.tick_radios();
        self.tick_quiet();
        let leave = self.status.linger.next_leave(self.settings.effective.media.linger);
        if leave.is_some_and(|leave| leave <= self.status.clock()) {
            let chip = self.chip_session();
            let stale = self.bars.iter().any(|bar| {
                bar.spec.lineup.contains(BarModule::Media) && bar.bar.media_shown().map(|shown| shown.token) != chip
            });
            if stale {
                self.refresh_bar_status();
            }
        }
        let now = Instant::now();
        for bar in &self.bars {
            bar.bar.follow_motion(self.motion_scale);
            if bar.shown && bar.bar.media_progress_moved(now) {
                bar.handle.invalidate_all();
            }
        }
        let ticked = match self.status_flyout.panel.as_mut().filter(|_| self.status_flyout.visible) {
            Some(StatusPanel::Media(panel)) => panel.tick(now),
            _ => false,
        };
        if ticked {
            self.place_and_draw_status();
        }
        self.tick_history_panel();
        self.tick_board();
    }
}
