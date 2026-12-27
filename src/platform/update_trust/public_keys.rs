//! The public keys an update may be signed with. Each is the X then the Y of a
//! P-256 point, as 128 hex digits. An empty one accepts nothing, so with both
//! empty every update is refused. `scripts/make-update-keys.ps1` writes the
//! two lines below.
//!
//! `HEXWAY_REHEARSAL_KEY`, set while building, takes the place of both with a
//! practice key and lets updates come over plain http from a test server. A
//! build without debug assertions, as every release is, stops when it is set.

/// The key releases are signed with.
const IN_USE: &str = "ed3ce40bbae910fa70278faed0a97f99d114e2c61942aef71b01fa3080228971a72e2f5801c8640be0f503223158e8c7444b42d7ef79e232031fca60dfc137bd";
/// The key kept apart, for the day the other one is lost or stolen.
const SPARE: &str = "ca3a0972b34f02870226137ad33a2ef583e32416057bd9e3c41a9fed4d08d28eef55c02b9532b62bfee39c7bf8f5fb4fed7d875a309e6811f65e49b110ca129c";

const PRACTICE: Option<&str> = option_env!("HEXWAY_REHEARSAL_KEY");

pub(super) const KEY_BYTES: usize = 64;

pub(super) type PublicKey = [u8; KEY_BYTES];

/// Whether this build trusts a practice key and not Hexway's own.
pub const REHEARSAL: bool = match PRACTICE {
    Some(hex) => !hex.is_empty(),
    None => false,
};

const _: () = assert!(cfg!(debug_assertions) || !REHEARSAL, "HEXWAY_REHEARSAL_KEY is set: a release takes no practice key");

/// The keys this build trusts.
pub(super) const TRUSTED: [Option<PublicKey>; 2] = match PRACTICE {
    Some(hex) if REHEARSAL => [key(hex), None],
    _ => [key(IN_USE), key(SPARE)],
};

/// The key written `hex`, or none when it is empty. Anything else stops the
/// build.
const fn key(hex: &str) -> Option<PublicKey> {
    let hex = hex.as_bytes();
    if hex.is_empty() {
        return None;
    }
    assert!(hex.len() == 2 * KEY_BYTES, "an update key is 128 hex digits");
    let mut bytes = [0; KEY_BYTES];
    let mut index = 0;
    while index < KEY_BYTES {
        bytes[index] = digit(hex[2 * index]) << 4 | digit(hex[2 * index + 1]);
        index += 1;
    }
    Some(bytes)
}

const fn digit(character: u8) -> u8 {
    match character {
        b'0'..=b'9' => character - b'0',
        b'a'..=b'f' => character - b'a' + 10,
        b'A'..=b'F' => character - b'A' + 10,
        _ => panic!("an update key is 128 hex digits"),
    }
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::{KEY_BYTES, key};

    #[test]
    fn a_key_reads_in_either_case_and_an_empty_one_is_none() {
        assert_eq!(key(""), None);
        assert_eq!(key(&"0fA9".repeat(32)), Some(std::array::from_fn(|index| [0x0F, 0xA9][index % 2])));
        assert_eq!(key(&"00".repeat(KEY_BYTES)), Some([0; KEY_BYTES]));
    }
}
