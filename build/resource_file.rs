//! The `.res` file format `link.exe` takes as an input: a 32-byte empty entry,
//! then one entry per resource, each a header naming its type and its id by
//! number, then its data, every part on a 4-byte boundary. Ids only, never
//! names, so every header has the same length.

/// The resource types the programs carry.
pub const RT_ICON: u16 = 3;
pub const RT_GROUP_ICON: u16 = 14;
pub const RT_VERSION: u16 = 16;
pub const RT_MANIFEST: u16 = 24;

/// US English, the language every resource is filed under.
pub const LANGUAGE_US_ENGLISH: u16 = 0x0409;

/// Moveable, pure and discardable: what the resource compiler writes. Windows
/// itself ignores them.
const MEMORY_FLAGS: u16 = 0x1030;

/// One resource: its type, its id, and its bytes.
pub struct Resource {
    pub kind: u16,
    pub id: u16,
    pub data: Vec<u8>,
}

/// The whole `.res` file holding `resources`, in order.
pub fn resource_file(resources: &[Resource]) -> Vec<u8> {
    let mut bytes = Vec::new();
    // The empty entry that marks a 32-bit resource file.
    write_entry(&mut bytes, 0, 0, 0, &[]);
    for resource in resources {
        write_entry(&mut bytes, resource.kind, resource.id, LANGUAGE_US_ENGLISH, &resource.data);
    }
    bytes
}

/// One entry: the header, then `data`, padded.
fn write_entry(bytes: &mut Vec<u8>, kind: u16, id: u16, language: u16, data: &[u8]) {
    let empty = kind == 0;
    bytes.extend_from_slice(&(data.len() as u32).to_le_bytes());
    // The header's own length: two sizes, type and id, version, flags,
    // language, version and characteristics.
    bytes.extend_from_slice(&32u32.to_le_bytes());
    for number in [kind, id] {
        // A number, not a name: 0xFFFF then the number; the empty entry's
        // are zero.
        bytes.extend_from_slice(&0xFFFFu16.to_le_bytes());
        bytes.extend_from_slice(&number.to_le_bytes());
    }
    bytes.extend_from_slice(&0u32.to_le_bytes());
    let flags: u16 = if empty { 0 } else { MEMORY_FLAGS };
    bytes.extend_from_slice(&flags.to_le_bytes());
    bytes.extend_from_slice(&language.to_le_bytes());
    bytes.extend_from_slice(&0u32.to_le_bytes());
    bytes.extend_from_slice(&0u32.to_le_bytes());
    bytes.extend_from_slice(data);
    pad_to_four(bytes);
}

/// Zeros up to the next 4-byte boundary.
pub fn pad_to_four(bytes: &mut Vec<u8>) {
    while bytes.len() % 4 != 0 {
        bytes.push(0);
    }
}
