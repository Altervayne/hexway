//! Telling which app a media session or a mixer session belongs to, by what
//! Windows says of it: a media session names its player by an app id (an
//! AppUserModelID, or a program's file name), a window carries an app id or
//! a program. A player matches a window that carries its app id, or whose
//! program's name is the app id's; a name to show falls back to the app id's
//! last part, without its extension. Windows names its current media
//! session by its app id alone, so the current one is the listed session
//! with that app id, a playing one first.

/// Whether a player with `app_id` is the app of a window carrying
/// `window_app_id` and running `program`.
pub(in crate::app) fn player_matches(app_id: &str, window_app_id: Option<&str>, program: &str) -> bool {
    if app_id.is_empty() {
        return false;
    }
    if window_app_id.is_some_and(|window| window.eq_ignore_ascii_case(app_id)) {
        return true;
    }
    let stem = file_stem(app_id);
    !stem.is_empty() && file_stem(program).eq_ignore_ascii_case(stem)
}

/// A name for a player Windows names only by `app_id`: its last part, with
/// no extension ("Spotify.exe" is "Spotify").
pub(in crate::app) fn player_name(app_id: &str) -> String {
    let tail = app_id.rsplit(['!', '\\', '/']).next().unwrap_or(app_id);
    file_stem(tail).to_owned()
}

/// The token of the session Windows calls current, named by `current_app`,
/// among `sessions` (each its token, its app id, and whether it plays): the
/// first playing one with that app id, else the first with it.
pub(in crate::app) fn current_token(current_app: Option<&str>, sessions: &[(u64, &str, bool)]) -> Option<u64> {
    let app_id = current_app.filter(|app_id| !app_id.is_empty())?;
    let mut same = sessions.iter().filter(|(_, session_app, _)| *session_app == app_id);
    let first = same.clone().next()?;
    Some(same.find(|(.., playing)| *playing).unwrap_or(first).0)
}

/// A path's or a name's file name without its extension.
fn file_stem(text: &str) -> &str {
    let file = text.rsplit(['\\', '/']).next().unwrap_or(text);
    match file.rsplit_once('.') {
        Some((stem, extension)) if !stem.is_empty() && extension.eq_ignore_ascii_case("exe") => stem,
        _ => file,
    }
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::{current_token, player_matches, player_name};

    #[test]
    fn a_player_matches_its_app_id_or_its_program_and_nothing_else() {
        assert!(player_matches("Spotify.exe", None, r"C:\Users\a\AppData\Roaming\Spotify\Spotify.exe"));
        assert!(player_matches("MSEdge", Some("msedge"), r"C:\Program Files\Edge\msedge.exe"));
        assert!(player_matches("chrome", None, r"C:\Program Files\Google\Chrome\chrome.exe"));
        assert!(!player_matches("Spotify.exe", None, r"C:\Windows\explorer.exe"));
        assert!(!player_matches("", Some(""), ""));
        let store = "Microsoft.ZuneMusic_8wekyb3d8bbwe!Microsoft.ZuneMusic";
        assert!(player_matches(store, Some(store), r"C:\Program Files\WindowsApps\x\Music.exe"));
        assert!(!player_matches(store, None, r"C:\Program Files\WindowsApps\x\Music.exe"));
        assert!(player_matches("SPOTIFY.EXE", None, r"C:\Users\a\AppData\Roaming\Spotify\spotify.exe"));
    }

    #[test]
    fn the_current_session_is_known_by_its_app_id_a_playing_one_first() {
        let sessions = [(1, "chrome", false), (2, "Spotify.exe", false), (3, "chrome", true), (4, "chrome", false)];
        assert_eq!(current_token(Some("Spotify.exe"), &sessions), Some(2));
        assert_eq!(current_token(Some("chrome"), &sessions), Some(3));
        assert_eq!(current_token(Some("chrome"), &sessions[..1]), Some(1));
        assert_eq!(current_token(Some("vlc"), &sessions), None);
        assert_eq!(current_token(Some(""), &[(5, "", true)]), None);
        assert_eq!(current_token(None, &sessions), None);
    }

    #[test]
    fn a_name_falls_back_to_the_app_ids_last_part() {
        assert_eq!(player_name("Spotify.exe"), "Spotify");
        assert_eq!(player_name("Microsoft.ZuneMusic_8wekyb3d8bbwe!Microsoft.ZuneMusic"), "Microsoft.ZuneMusic");
        assert_eq!(player_name("chrome"), "chrome");
    }
}
