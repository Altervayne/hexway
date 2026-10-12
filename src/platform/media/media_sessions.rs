//! The media sessions: Windows' session manager, asked for once with a
//! limit, with handlers for the session list and the current session; each
//! session with handlers for its properties, its playback and its timeline.
//! Every handler only nudges the worker. A session's title, artist and art
//! are read again only after its properties changed, each read waited for
//! with a limit, so a frozen player costs its own read and nothing else.
//! Sessions have no stable identity of their own, and Windows may hand a new
//! object for each at every ask: each is known by its COM identity or else
//! its player's app id across reads, and handed up under a number of ours;
//! the current session is named by its app id alone. Transport
//! commands are sent and never waited for; their answer only nudges. Every
//! handler is removed when the session goes or the whole drops.

// -- Std Imports --
use std::marker::PhantomData;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

// -- Windows Imports --
use windows::Foundation::TypedEventHandler;
use windows::Media::Control::{
    GlobalSystemMediaTransportControlsSession as Session,
    GlobalSystemMediaTransportControlsSessionManager as Manager,
};
use windows::core::{IUnknown, Interface};

// -- Crate Imports --
use super::super::bounded_wait::{CALL_LIMIT, finished_within};
use super::super::sound::Nudge;
use super::media_reading::{MediaAction, MediaReading, pair_by_app_id};
use super::watched_session::{Watched, read_properties, reading_of, unwatch};

/// The session manager and the sessions it lists.
pub struct MediaSessions {
    manager: Manager,
    handlers: [i64; 2],
    sessions: Vec<Watched>,
    next_token: u64,
    nudge: Nudge,
    _not_send: PhantomData<*const ()>,
}

impl MediaSessions {
    /// Ask Windows for its session manager and listen to it, its changes
    /// calling `nudge`. `None` when it does not answer within the limit.
    pub fn open(nudge: Nudge) -> Option<MediaSessions> {
        let request = Manager::RequestAsync().ok()?;
        let answered = finished_within(CALL_LIMIT, |done| {
            request.when(move |_| {
                let _ = done.send(());
            })
        });
        if !answered {
            return None;
        }
        let manager = request.GetResults().ok()?;
        let on_list = nudge.clone();
        let listed = manager
            .SessionsChanged(&TypedEventHandler::new(move |_, _| {
                on_list();
                Ok(())
            }))
            .ok()?;
        let on_current = nudge.clone();
        let current = manager.CurrentSessionChanged(&TypedEventHandler::new(move |_, _| {
            on_current();
            Ok(())
        }));
        let Ok(current) = current else {
            let _ = manager.RemoveSessionsChanged(listed);
            return None;
        };
        let mut sessions = MediaSessions {
            manager,
            handlers: [listed, current],
            sessions: Vec::new(),
            next_token: 1,
            nudge,
            _not_send: PhantomData,
        };
        sessions.refresh();
        Some(sessions)
    }

    /// Read the session list again: new sessions are heard from now on,
    /// those that left forgotten. A session handed as a new object keeps
    /// its number, words and art, and is heard through the new object.
    pub fn refresh(&mut self) {
        let Ok(list) = self.manager.GetSessions() else {
            return;
        };
        let mut listed: Vec<(Session, IUnknown, String)> = Vec::new();
        for index in 0..list.Size().unwrap_or(0) {
            let Ok(session) = list.GetAt(index) else {
                continue;
            };
            let Ok(identity) = session.cast::<IUnknown>() else {
                continue;
            };
            let app_id = session.SourceAppUserModelId().map(|text| text.to_string()).unwrap_or_default();
            listed.push((session, identity, app_id));
        }
        let mut kept: Vec<Option<Watched>> = std::mem::take(&mut self.sessions).into_iter().map(Some).collect();
        let mut found: Vec<Option<Watched>> = listed
            .iter()
            .map(|(_, identity, _)| {
                let at = kept.iter().position(|old| old.as_ref().is_some_and(|old| old.identity == *identity))?;
                kept[at].take()
            })
            .collect();
        let rest: Vec<usize> = (0..kept.len()).filter(|&index| kept[index].is_some()).collect();
        let unfound: Vec<usize> = (0..listed.len()).filter(|&index| found[index].is_none()).collect();
        let rest_ids: Vec<&str> = rest.iter().filter_map(|&index| kept[index].as_ref()).map(|old| old.app_id.as_str()).collect();
        let unfound_ids: Vec<&str> = unfound.iter().map(|&index| listed[index].2.as_str()).collect();
        let mut moved: Vec<Option<Watched>> = (0..listed.len()).map(|_| None).collect();
        for (&index, pair) in unfound.iter().zip(pair_by_app_id(&rest_ids, &unfound_ids)) {
            moved[index] = pair.and_then(|at| kept[rest[at]].take());
        }
        let mut seen = Vec::new();
        for (index, (session, identity, app_id)) in listed.into_iter().enumerate() {
            if let Some(same) = found[index].take() {
                seen.push(same);
            } else if let Some(old) = moved[index].take() {
                seen.push(self.rewatch(old, session, identity));
            } else if let Some(watched) = self.watch(session, identity, app_id) {
                seen.push(watched);
            }
        }
        for gone in kept.into_iter().flatten() {
            unwatch(&gone);
        }
        self.sessions = seen;
    }

    /// Every session and the app id of the current one, the properties
    /// read again where they changed.
    pub fn read(&mut self) -> MediaReading {
        let current_app = self
            .manager
            .GetCurrentSession()
            .ok()
            .and_then(|session| session.SourceAppUserModelId().ok())
            .map(|text| text.to_string());
        for watched in &mut self.sessions {
            if watched.stale.swap(false, Ordering::SeqCst) {
                read_properties(watched);
            }
        }
        MediaReading {
            current_app,
            sessions: self.sessions.iter().map(reading_of).collect(),
        }
    }

    /// Send `action` to the session `token`. The player's answer nudges the
    /// worker, which reads what it did. Returns whether it was sent.
    pub fn command(&self, token: u64, action: MediaAction) -> bool {
        let Some(watched) = self.sessions.iter().find(|watched| watched.token == token) else {
            return false;
        };
        let session = &watched.session;
        let sent = match action {
            MediaAction::TogglePlayPause => session.TryTogglePlayPauseAsync(),
            MediaAction::Next => session.TrySkipNextAsync(),
            MediaAction::Previous => session.TrySkipPreviousAsync(),
            MediaAction::Seek(ticks) => session.TryChangePlaybackPositionAsync(ticks),
        };
        let nudge = self.nudge.clone();
        sent.and_then(|operation| operation.when(move |_| nudge())).is_ok()
    }

    /// Hear `old`'s session through `session`, the new object Windows
    /// handed for it, keeping its number, words and art; through the old
    /// object still when the new one takes no handler.
    fn rewatch(&mut self, old: Watched, session: Session, identity: IUnknown) -> Watched {
        let Some(fresh) = self.watch(session, identity, old.app_id.clone()) else {
            return old;
        };
        unwatch(&old);
        fresh.stale.store(old.stale.load(Ordering::SeqCst), Ordering::SeqCst);
        Watched {
            token: old.token,
            title: old.title,
            artist: old.artist,
            art: old.art,
            ..fresh
        }
    }

    fn watch(&mut self, session: Session, identity: IUnknown, app_id: String) -> Option<Watched> {
        let stale = Arc::new(AtomicBool::new(true));
        let (marked, on_properties) = (Arc::clone(&stale), self.nudge.clone());
        let properties = session
            .MediaPropertiesChanged(&TypedEventHandler::new(move |_, _| {
                marked.store(true, Ordering::SeqCst);
                on_properties();
                Ok(())
            }))
            .ok()?;
        let on_playback = self.nudge.clone();
        let playback = session.PlaybackInfoChanged(&TypedEventHandler::new(move |_, _| {
            on_playback();
            Ok(())
        }));
        let on_timeline = self.nudge.clone();
        let timeline = session.TimelinePropertiesChanged(&TypedEventHandler::new(move |_, _| {
            on_timeline();
            Ok(())
        }));
        let (Ok(playback), Ok(timeline)) = (playback, timeline) else {
            let _ = session.RemoveMediaPropertiesChanged(properties);
            return None;
        };
        let token = self.next_token;
        self.next_token += 1;
        Some(Watched {
            token,
            identity,
            app_id,
            session,
            handlers: [properties, playback, timeline],
            stale,
            title: String::new(),
            artist: String::new(),
            art: None,
        })
    }
}

impl Drop for MediaSessions {
    fn drop(&mut self) {
        for watched in &self.sessions {
            unwatch(watched);
        }
        let _ = self.manager.RemoveSessionsChanged(self.handlers[0]);
        let _ = self.manager.RemoveCurrentSessionChanged(self.handlers[1]);
    }
}
