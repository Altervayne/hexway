//! Hexboard's state, `%LOCALAPPDATA%\Hexboard\state.ini`: under `[state]`,
//! whether recording is paused and the filter the panel was last left on. It
//! is state, not intent: it never roams and keeps no save point, and it is
//! saved as Hexsnap's is. A value that does not read is its default; a file
//! that cannot be read at all counts as paused, since it may say so.

// -- Std Imports --
use std::path::Path;

// -- Crate Imports --
use super::tokens::{PanelFilter, Pause};
use crate::config::decode::decode;
use crate::config::hexsnap::{StateNotSaved, save_as_read};
use crate::config::ini::parse;
use crate::config::settings::{StoreOperation, read_settings_bytes};

const SECTION_STATE: &str = "state";
const KEY_PAUSED: &str = "paused";
const KEY_FILTER: &str = "filter";
const HEADER: &str = "; Hexboard keeps here whether it is paused and the filter you used last. Deleting it resets them.";

/// What Hexboard remembers between runs.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct HexboardState {
    pub paused: Pause,
    pub filter: PanelFilter,
}

impl Default for HexboardState {
    fn default() -> HexboardState {
        HexboardState { paused: Pause::Off, filter: PanelFilter::All }
    }
}

/// One change to the state, applied to the file as it reads at the save.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum HexboardStateChange {
    Pause(Pause),
    Filter(PanelFilter),
}

impl HexboardState {
    /// This state with `change` applied.
    pub fn changed(mut self, change: HexboardStateChange) -> HexboardState {
        match change {
            HexboardStateChange::Pause(paused) => self.paused = paused,
            HexboardStateChange::Filter(filter) => self.filter = filter,
        }
        self
    }

    /// The state a file's bytes hold; `None` when the bytes do not decode.
    fn from_bytes(bytes: &[u8]) -> Option<HexboardState> {
        let text = decode(bytes).ok()?;
        let document = parse(&text, &mut Vec::new());
        let value = |key: &str| {
            document
                .section(SECTION_STATE)
                .and_then(|section| section.entry(key))
                .map(|entry| entry.value.as_str())
                .unwrap_or_default()
        };
        let mut state = HexboardState::default();
        if let Ok(paused) = Pause::parse(value(KEY_PAUSED)) {
            state.paused = paused;
        }
        if let Ok(filter) = PanelFilter::parse(value(KEY_FILTER)) {
            state.filter = filter;
        }
        Some(state)
    }

    /// The operations that write every key.
    fn operations(self) -> Vec<StoreOperation> {
        let set = |key: &str, value: &str| StoreOperation::SetKey {
            section: SECTION_STATE.to_owned(),
            key: key.to_owned(),
            value: value.to_owned(),
        };
        vec![set(KEY_PAUSED, &self.paused.text()), set(KEY_FILTER, self.filter.token())]
    }
}

/// Read the state at `path`. A missing file holds nothing. One that cannot be
/// read or decoded is paused until a later read succeeds, and said.
pub fn load_hexboard_state(path: Option<&Path>) -> HexboardState {
    let read = match path.map(read_settings_bytes) {
        Some(Ok(Some(bytes))) => HexboardState::from_bytes(&bytes),
        Some(Err(_)) => None,
        Some(Ok(None)) | None => return HexboardState::default(),
    };
    read.unwrap_or_else(|| {
        eprintln!("hexway: Hexboard's state.ini could not be read; recording stays paused until it can");
        HexboardState { paused: Pause::On, ..HexboardState::default() }
    })
}

/// Apply `change` to the `state.ini` at `path` and write it, keeping any line
/// of the person's own. Returns the state as written.
pub fn save_hexboard_state(path: &Path, change: HexboardStateChange) -> Result<HexboardState, StateNotSaved> {
    save_as_read(path, HEADER, |current| {
        let state = current.and_then(HexboardState::from_bytes).unwrap_or_default().changed(change);
        (state, state.operations())
    })
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::{HexboardState, HexboardStateChange, load_hexboard_state, save_hexboard_state};
    use crate::config::hexboard::tokens::{PanelFilter, Pause};
    use crate::config::scratch::ScratchDirectory;

    #[test]
    fn a_state_round_trips_with_each_pause_and_keeps_the_person_s_own_lines() {
        let scratch = ScratchDirectory::new("hexboard_state_round_trip");
        let path = scratch.path.join("Hexboard").join("state.ini");
        assert_eq!(load_hexboard_state(Some(&path)), HexboardState::default());
        assert!(!path.parent().unwrap().exists(), "reading creates nothing");
        for (pause, line) in [
            (Pause::On, "paused = on"),
            (Pause::Until(1_766_400_000_000), "paused = until 1766400000000"),
            (Pause::Off, "paused = off"),
        ] {
            let saved = save_hexboard_state(&path, HexboardStateChange::Pause(pause)).expect("saved");
            assert_eq!(saved.paused, pause);
            let written = std::fs::read_to_string(&path).unwrap();
            assert!(written.starts_with("; Hexboard keeps here") && written.contains(line), "{written:?}");
            assert_eq!(load_hexboard_state(Some(&path)), saved);
        }
        let mine = scratch.write("mine.ini", b"; mine\r\n[state]\r\npaused = on\r\nnote = x\r\n");
        let kept = save_hexboard_state(&mine, HexboardStateChange::Filter(PanelFilter::Images)).expect("saved");
        assert_eq!(kept, HexboardState { paused: Pause::On, filter: PanelFilter::Images });
        let text = std::fs::read_to_string(&mine).unwrap();
        assert!(text.starts_with("; mine\r\n") && text.contains("note = x\r\n"), "{text:?}");
        assert_eq!(load_hexboard_state(Some(&mine)), kept);
    }

    #[test]
    fn values_that_do_not_read_are_their_defaults_and_a_file_that_does_not_is_paused() {
        let scratch = ScratchDirectory::new("hexboard_state_odd");
        let odd = scratch.write("odd.ini", b"[state]\npaused = maybe\nfilter = colours\n");
        assert_eq!(load_hexboard_state(Some(&odd)), HexboardState::default());
        let broken = scratch.write("broken.ini", &[0xFF, 0xFE, 0x00, 0x00]);
        let paused = HexboardState { paused: Pause::On, ..HexboardState::default() };
        assert_eq!(load_hexboard_state(Some(&broken)), paused);
        // A folder where the file should be cannot be read either.
        assert_eq!(load_hexboard_state(Some(&scratch.path)), paused);
        assert_eq!(load_hexboard_state(None), HexboardState::default());
    }
}
