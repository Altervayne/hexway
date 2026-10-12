//! Payloads written the way shell32 writes them, field by field at the
//! offsets real senders use: the icon message of 1484 bytes and the rect
//! request of 40.

/// An icon message's fields, as a sender sets them.
#[derive(Clone)]
pub(super) struct IconPayload {
    pub(super) signature: u32,
    pub(super) command: u32,
    pub(super) size: u32,
    pub(super) owner: u32,
    pub(super) uid: u32,
    pub(super) flags: u32,
    pub(super) callback: u32,
    pub(super) icon: u32,
    pub(super) tip: Vec<u16>,
    pub(super) state: u32,
    pub(super) state_mask: u32,
    pub(super) info: Vec<u16>,
    pub(super) timeout_or_version: u32,
    pub(super) info_title: Vec<u16>,
    pub(super) info_flags: u32,
    pub(super) guid: [u8; 16],
    pub(super) balloon_icon: u32,
    pub(super) path: Vec<u16>,
    /// How many bytes go out; 1484 as shell32 sends them.
    pub(super) length: usize,
}

pub(super) fn wide(text: &str) -> Vec<u16> {
    text.encode_utf16().collect()
}

impl Default for IconPayload {
    fn default() -> IconPayload {
        IconPayload {
            signature: 0x3475_3423,
            command: 0,
            size: 956,
            owner: 0x0004_0A2C,
            uid: 1,
            flags: 0x7,
            callback: 0x0401,
            icon: 0x1234_5678,
            tip: wide("Sync"),
            state: 0,
            state_mask: 0,
            info: Vec::new(),
            timeout_or_version: 0,
            info_title: Vec::new(),
            info_flags: 0,
            guid: [0; 16],
            balloon_icon: 0,
            path: wide("C:\\proto\\tray_app.exe"),
            length: 1484,
        }
    }
}

fn put_word(bytes: &mut [u8], offset: usize, value: u32) {
    bytes[offset..offset + 4].copy_from_slice(&value.to_le_bytes());
}

/// Write `text` into the array of `count` characters at `offset`, cut to the
/// array, NUL-terminated only when there is room.
fn put_wide(bytes: &mut [u8], offset: usize, count: usize, text: &[u16]) {
    for (index, unit) in text.iter().take(count).enumerate() {
        bytes[offset + index * 2..offset + index * 2 + 2].copy_from_slice(&unit.to_le_bytes());
    }
}

impl IconPayload {
    pub(super) fn bytes(&self) -> Vec<u8> {
        let mut bytes = vec![0u8; self.length.max(1484)];
        put_word(&mut bytes, 0, self.signature);
        put_word(&mut bytes, 4, self.command);
        let data = 8;
        put_word(&mut bytes, data, self.size);
        put_word(&mut bytes, data + 4, self.owner);
        put_word(&mut bytes, data + 8, self.uid);
        put_word(&mut bytes, data + 12, self.flags);
        put_word(&mut bytes, data + 16, self.callback);
        put_word(&mut bytes, data + 20, self.icon);
        put_wide(&mut bytes, data + 24, 128, &self.tip);
        put_word(&mut bytes, data + 280, self.state);
        put_word(&mut bytes, data + 284, self.state_mask);
        put_wide(&mut bytes, data + 288, 256, &self.info);
        put_word(&mut bytes, data + 800, self.timeout_or_version);
        put_wide(&mut bytes, data + 804, 64, &self.info_title);
        put_word(&mut bytes, data + 932, self.info_flags);
        bytes[data + 936..data + 952].copy_from_slice(&self.guid);
        put_word(&mut bytes, data + 952, self.balloon_icon);
        put_wide(&mut bytes, 964, 260, &self.path);
        bytes.truncate(self.length);
        bytes
    }
}

/// A rect request for `part` (1 the position, 2 the size).
pub(super) fn rect_payload(part: u32, owner: u32, uid: u32, guid: [u8; 16]) -> Vec<u8> {
    let mut bytes = vec![0u8; 40];
    put_word(&mut bytes, 0, 0x3475_3423);
    put_word(&mut bytes, 4, part);
    put_word(&mut bytes, 8, 32);
    put_word(&mut bytes, 16, owner);
    put_word(&mut bytes, 20, uid);
    bytes[24..40].copy_from_slice(&guid);
    bytes
}

/// The GUID `7820AE78-23E3-4229-82C1-E41CB67D5B9C` in wire order.
pub(super) const SAFELY_REMOVE: [u8; 16] = [
    0x78, 0xAE, 0x20, 0x78, 0xE3, 0x23, 0x29, 0x42, 0x82, 0xC1, 0xE4, 0x1C, 0xB6, 0x7D, 0x5B, 0x9C,
];
