//! An icon's message (`dwData` 1): the signature, the `NIM_*` command, the
//! 956-byte `NOTIFYICONDATA` with 32-bit handles whatever the sender's
//! bitness, and on `NIM_ADD` the sender's program path in 260 wide
//! characters. Only the fields the flags name are read; unknown flag bits
//! are ignored. A command, a size, a version, a callback below `WM_USER` or
//! a nil GUID the layout does not allow refuses the message.

// -- Crate Imports --
use super::admission::Refusal;
use super::text::{SenderPath, one_line, tip_lines};
use super::wire::{MOST_PAYLOAD_BYTES, SIGNATURE, guid_at, wide_at, word_at};
use crate::ui::copy::ShownText;

/// Where the icon data starts, after the signature and the command.
const DATA_OFFSET: usize = 8;
/// The icon data's size as it arrives, and the bytes up to its end.
pub(super) const DATA_SIZE: u32 = 956;
pub(super) const HEADER_AND_DATA: usize = DATA_OFFSET + DATA_SIZE as usize;
/// The sender's program path after the data, and the payload with it.
const PATH_CHARACTERS: usize = 260;
pub(super) const WITH_PATH: usize = HEADER_AND_DATA + PATH_CHARACTERS * 2;

/// Offsets inside the icon data.
const OWNER: usize = 4;
const UID: usize = 8;
const FLAGS: usize = 12;
const CALLBACK: usize = 16;
const ICON: usize = 20;
const TIP: usize = 24;
const TIP_CHARACTERS: usize = 128;
const STATE: usize = 280;
const STATE_MASK: usize = 284;
const INFO: usize = 288;
const INFO_CHARACTERS: usize = 256;
const TIMEOUT_OR_VERSION: usize = 800;
const INFO_TITLE: usize = 804;
const INFO_TITLE_CHARACTERS: usize = 64;
const INFO_FLAGS: usize = 932;
const GUID: usize = 936;
const BALLOON_ICON: usize = 952;
/// Where the GUID sits in the whole payload.
pub(super) const GUID_AT: usize = DATA_OFFSET + GUID;

/// The flags naming which fields carry something.
const NIF_MESSAGE: u32 = 0x01;
const NIF_ICON: u32 = 0x02;
const NIF_TIP: u32 = 0x04;
const NIF_STATE: u32 = 0x08;
const NIF_INFO: u32 = 0x10;
const NIF_GUID: u32 = 0x20;
const NIF_SHOWTIP: u32 = 0x80;
/// The lowest message an app may name as its callback.
pub(super) const WM_USER: u32 = 0x0400;

/// What an app asks of its icon.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum TrayCommand {
    Add,
    Modify,
    Delete,
    SetFocus,
    SetVersion,
}

impl TrayCommand {
    fn of(code: u32) -> Option<TrayCommand> {
        Some(match code {
            0 => TrayCommand::Add,
            1 => TrayCommand::Modify,
            2 => TrayCommand::Delete,
            3 => TrayCommand::SetFocus,
            4 => TrayCommand::SetVersion,
            _ => return None,
        })
    }
}

/// A balloon an app asked for, as data: showing it is the tray's choice.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Balloon {
    pub(crate) title: ShownText,
    pub(crate) text: ShownText,
    /// `NIIF_*` as sent; unknown bits are the reader's to ignore.
    pub(crate) flags: u32,
    pub(crate) timeout_milliseconds: u32,
    /// The balloon's own picture's handle bits, when one is named.
    pub(crate) icon: Option<u32>,
}

/// One decoded icon message. A field the flags do not name is `None`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct IconMessage {
    pub(crate) command: TrayCommand,
    /// The owner window's handle bits, as a 32-bit value.
    pub(crate) owner: u32,
    pub(crate) uid: u32,
    pub(crate) guid: Option<u128>,
    pub(crate) callback: Option<u32>,
    pub(crate) icon: Option<u32>,
    pub(crate) tip: Option<Vec<ShownText>>,
    /// The state bits and the mask saying which of them to change.
    pub(crate) state: Option<(u32, u32)>,
    pub(crate) balloon: Option<Balloon>,
    /// The version asked for on `NIM_SETVERSION`: 0, 3 or 4.
    pub(crate) version: Option<u32>,
    /// The app asks for Hexway's tooltip even at version 4.
    pub(crate) shows_tip: bool,
    /// The sender's program, on `NIM_ADD`.
    pub(crate) program: Option<SenderPath>,
}

/// Decode an icon payload of `bytes`, or say why it is refused.
pub(crate) fn decode_icon_message(bytes: &[u8]) -> Result<IconMessage, Refusal> {
    if bytes.len() < HEADER_AND_DATA || bytes.len() > MOST_PAYLOAD_BYTES {
        return Err(Refusal::Size);
    }
    if word_at(bytes, 0) != Some(SIGNATURE) {
        return Err(Refusal::Signature);
    }
    let command = word_at(bytes, 4).and_then(TrayCommand::of).ok_or(Refusal::Command)?;
    let field = |offset: usize| word_at(bytes, DATA_OFFSET + offset).ok_or(Refusal::Size);
    if field(0)? != DATA_SIZE {
        return Err(Refusal::Size);
    }
    let flags = field(FLAGS)?;
    let named = |flag: u32| flags & flag != 0;
    let guid = if named(NIF_GUID) {
        Some(guid_at(bytes, DATA_OFFSET + GUID).ok_or(Refusal::NilGuid)?)
    } else {
        None
    };
    let callback = if named(NIF_MESSAGE) {
        let message = field(CALLBACK)?;
        if message < WM_USER {
            return Err(Refusal::Callback);
        }
        Some(message)
    } else {
        None
    };
    let version = if command == TrayCommand::SetVersion {
        let version = field(TIMEOUT_OR_VERSION)?;
        if !matches!(version, 0 | 3 | 4) {
            return Err(Refusal::Version);
        }
        Some(version)
    } else {
        None
    };
    let wide = |offset: usize, count: usize| wide_at(bytes, DATA_OFFSET + offset, count).ok_or(Refusal::Size);
    let tip = if named(NIF_TIP) { Some(tip_lines(&wide(TIP, TIP_CHARACTERS)?)) } else { None };
    let balloon = if named(NIF_INFO) {
        let icon = field(BALLOON_ICON)?;
        Some(Balloon {
            title: one_line(&wide(INFO_TITLE, INFO_TITLE_CHARACTERS)?),
            text: one_line(&wide(INFO, INFO_CHARACTERS)?),
            flags: field(INFO_FLAGS)?,
            timeout_milliseconds: field(TIMEOUT_OR_VERSION)?,
            icon: (icon != 0).then_some(icon),
        })
    } else {
        None
    };
    let program = if command == TrayCommand::Add && bytes.len() >= WITH_PATH {
        wide_at(bytes, HEADER_AND_DATA, PATH_CHARACTERS).and_then(|units| SenderPath::of(&units))
    } else {
        None
    };
    Ok(IconMessage {
        command,
        owner: field(OWNER)?,
        uid: field(UID)?,
        guid,
        callback,
        icon: if named(NIF_ICON) { Some(field(ICON)?) } else { None },
        tip,
        state: if named(NIF_STATE) { Some((field(STATE)?, field(STATE_MASK)?)) } else { None },
        balloon,
        version,
        shows_tip: named(NIF_SHOWTIP),
        program,
    })
}
