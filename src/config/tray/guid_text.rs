//! A GUID as text, `{8-4-4-4-12}` hex in any case with or without its
//! braces, and as the one number the tray keeps it as: its sixteen bytes in
//! the order an app's message carries them (the first three groups little
//! endian, the last two as written), read little endian.

/// The GUID `text` names, or `None` for text that is not one or names the
/// nil GUID.
pub fn parse_guid(text: &str) -> Option<u128> {
    let text = text.trim();
    let inner = text.strip_prefix('{').and_then(|rest| rest.strip_suffix('}')).unwrap_or(text);
    let groups: Vec<&str> = inner.split('-').collect();
    let widths = [8, 4, 4, 4, 12];
    if groups.len() != widths.len()
        || groups.iter().zip(widths).any(|(group, width)| group.len() != width || !group.bytes().all(|byte| byte.is_ascii_hexdigit()))
    {
        return None;
    }
    let first = u32::from_str_radix(groups[0], 16).ok()?;
    let second = u16::from_str_radix(groups[1], 16).ok()?;
    let third = u16::from_str_radix(groups[2], 16).ok()?;
    let tail = format!("{}{}", groups[3], groups[4]);
    let mut bytes = [0u8; 16];
    bytes[..4].copy_from_slice(&first.to_le_bytes());
    bytes[4..6].copy_from_slice(&second.to_le_bytes());
    bytes[6..8].copy_from_slice(&third.to_le_bytes());
    for (index, slot) in bytes[8..].iter_mut().enumerate() {
        *slot = u8::from_str_radix(&tail[index * 2..index * 2 + 2], 16).ok()?;
    }
    let guid = u128::from_le_bytes(bytes);
    (guid != 0).then_some(guid)
}

/// `guid` as Hexway writes it: upper case, in braces.
pub fn guid_text(guid: u128) -> String {
    let bytes = guid.to_le_bytes();
    let first = u32::from_le_bytes([bytes[0], bytes[1], bytes[2], bytes[3]]);
    let second = u16::from_le_bytes([bytes[4], bytes[5]]);
    let third = u16::from_le_bytes([bytes[6], bytes[7]]);
    let tail: String = bytes[8..].iter().map(|byte| format!("{byte:02X}")).collect();
    format!("{{{first:08X}-{second:04X}-{third:04X}-{}-{}}}", &tail[..4], &tail[4..])
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::{guid_text, parse_guid};

    /// Safely Remove Hardware's GUID in the order an app's message carries it.
    const SAFELY_REMOVE: [u8; 16] = [
        0x78, 0xAE, 0x20, 0x78, 0xE3, 0x23, 0x29, 0x42, 0x82, 0xC1, 0xE4, 0x1C, 0xB6, 0x7D, 0x5B, 0x9C,
    ];

    #[test]
    fn a_guid_reads_in_the_byte_order_messages_carry_and_writes_back_the_same() {
        let wire = u128::from_le_bytes(SAFELY_REMOVE);
        assert_eq!(parse_guid("{7820AE78-23E3-4229-82C1-E41CB67D5B9C}"), Some(wire));
        assert_eq!(parse_guid(" 7820ae78-23e3-4229-82c1-e41cb67d5b9c "), Some(wire));
        assert_eq!(guid_text(wire), "{7820AE78-23E3-4229-82C1-E41CB67D5B9C}");
    }

    #[test]
    fn text_that_is_not_a_guid_or_names_the_nil_one_reads_as_none() {
        for text in [
            "",
            "{7820AE78-23E3-4229-82C1-E41CB67D5B9}",
            "7820AE78-23E3-4229-82C1E41CB67D5B9C",
            "{7820AE78-23E3-4229-82C1-E41CB67D5B9G}",
            "{00000000-0000-0000-0000-000000000000}",
            "{+820AE78-23E3-4229-82C1-E41CB67D5B9C}",
            "{7820AE78-23E3-4229-82C1-E41CB67D5B9C",
        ] {
            assert_eq!(parse_guid(text), None, "{text}");
        }
    }
}
