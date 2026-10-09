//! What a connected screen is, apart from the `\\.\DISPLAYn` name Windows
//! renumbers on a dock or a driver reset: the monitor's device interface path
//! (its EDID maker and product, and the connection it sits on), and from the
//! EDID block the system keeps in the registry, the maker, product, serial
//! number, serial text and the monitor's own name. Both are local reads; no
//! monitor is asked anything. The EDID decoding is pure and tested.

// -- Windows Imports --
use windows::Win32::Graphics::Gdi::{DISPLAY_DEVICEW, EnumDisplayDevicesW};
use windows::Win32::System::Registry::{HKEY_LOCAL_MACHINE, RRF_RT_REG_BINARY, RegGetValueW};
use windows::Win32::UI::WindowsAndMessaging::EDD_GET_DEVICE_INTERFACE_NAME;
use windows::core::{PCWSTR, w};

/// The length of a base EDID block.
const BLOCK: usize = 128;
/// Where the four display descriptors start, and their length.
const DESCRIPTORS: [usize; 4] = [54, 72, 90, 108];
const DESCRIPTOR: usize = 18;
/// The descriptor tags this reads.
const SERIAL_TEXT_TAG: u8 = 0xFF;
const NAME_TAG: u8 = 0xFC;

/// A connected screen's identity clues. Any may be missing.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ScreenIdentity {
    /// The monitor's device interface path, as Windows writes it.
    pub device_path: Option<String>,
    /// The three-letter maker code.
    pub manufacturer: Option<String>,
    /// The product code, four upper-case hex digits.
    pub product: Option<String>,
    /// The serial number, when the monitor gives one other than zero.
    pub serial_number: Option<u32>,
    pub serial_text: Option<String>,
    /// The monitor's own name.
    pub name: Option<String>,
}

/// The identity of the screen whose display device is `device_name`.
pub fn screen_identity(device_name: &str) -> ScreenIdentity {
    let Some(device_path) = interface_path(device_name) else {
        return ScreenIdentity::default();
    };
    let edid = registry_edid(&device_path).unwrap_or_default();
    ScreenIdentity {
        device_path: Some(device_path),
        ..decode_edid(&edid)
    }
}

/// The interface path of the monitor on the display device `device_name`.
fn interface_path(device_name: &str) -> Option<String> {
    let wide: Vec<u16> = device_name.encode_utf16().chain(Some(0)).collect();
    let mut device = DISPLAY_DEVICEW {
        cb: size_of::<DISPLAY_DEVICEW>() as u32,
        ..Default::default()
    };
    // SAFETY: a NUL-terminated name and a sized structure, both outliving the
    // call.
    let found = unsafe {
        EnumDisplayDevicesW(
            PCWSTR(wide.as_ptr()),
            0,
            &mut device,
            EDD_GET_DEVICE_INTERFACE_NAME,
        )
    };
    let path = text_of(&device.DeviceID);
    (found.as_bool() && !path.is_empty()).then_some(path)
}

/// The EDID the system keeps for the monitor at `device_path`:
/// `\\?\DISPLAY#<hardware id>#<instance>#{class}` names the key
/// `Enum\DISPLAY\<hardware id>\<instance>\Device Parameters`.
fn registry_edid(device_path: &str) -> Option<Vec<u8>> {
    let mut parts = device_path.split('#');
    let (_, hardware, instance) = (parts.next()?, parts.next()?, parts.next()?);
    let key = format!(
        "SYSTEM\\CurrentControlSet\\Enum\\DISPLAY\\{hardware}\\{instance}\\Device Parameters"
    );
    let wide: Vec<u16> = key.encode_utf16().chain(Some(0)).collect();
    let mut length = 0u32;
    // SAFETY: asks only the value's length, written into the local.
    let sized = unsafe {
        RegGetValueW(
            HKEY_LOCAL_MACHINE,
            PCWSTR(wide.as_ptr()),
            w!("EDID"),
            RRF_RT_REG_BINARY,
            None,
            None,
            Some(&mut length),
        )
    };
    if sized.is_err() || length == 0 {
        return None;
    }
    let mut bytes = vec![0u8; length as usize];
    // SAFETY: a NUL-terminated key name, and a buffer of the length the
    // registry gave, passed with it.
    let read = unsafe {
        RegGetValueW(
            HKEY_LOCAL_MACHINE,
            PCWSTR(wide.as_ptr()),
            w!("EDID"),
            RRF_RT_REG_BINARY,
            None,
            Some(bytes.as_mut_ptr() as *mut core::ffi::c_void),
            Some(&mut length),
        )
    };
    read.is_ok().then(|| {
        bytes.truncate(length as usize);
        bytes
    })
}

/// The clues an EDID block gives; none when it is not one.
pub(super) fn decode_edid(edid: &[u8]) -> ScreenIdentity {
    const HEADER: [u8; 8] = [0x00, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0x00];
    if edid.len() < BLOCK || edid[..8] != HEADER {
        return ScreenIdentity::default();
    }
    let maker = u16::from_be_bytes([edid[8], edid[9]]);
    let letters: Option<String> = [10, 5, 0]
        .iter()
        .map(|shift| {
            let code = ((maker >> shift) & 0x1F) as u8;
            (1..=26)
                .contains(&code)
                .then(|| char::from(b'A' + code - 1))
        })
        .collect();
    let product = u16::from_le_bytes([edid[10], edid[11]]);
    let serial = u32::from_le_bytes([edid[12], edid[13], edid[14], edid[15]]);
    let descriptor = |tag: u8| {
        DESCRIPTORS.iter().find_map(|start| {
            let block = &edid[*start..start + DESCRIPTOR];
            (block[..3] == [0, 0, 0] && block[3] == tag).then(|| descriptor_text(&block[5..]))
        })
    };
    ScreenIdentity {
        device_path: None,
        manufacturer: letters,
        product: Some(format!("{product:04X}")),
        serial_number: (serial != 0).then_some(serial),
        serial_text: descriptor(SERIAL_TEXT_TAG).filter(|text| !text.is_empty()),
        name: descriptor(NAME_TAG).filter(|text| !text.is_empty()),
    }
}

/// A descriptor's text: printable ASCII up to the line feed, trimmed.
fn descriptor_text(bytes: &[u8]) -> String {
    bytes
        .iter()
        .take_while(|byte| **byte != 0x0A && **byte != 0)
        .filter(|byte| byte.is_ascii_graphic() || **byte == b' ')
        .map(|byte| char::from(*byte))
        .collect::<String>()
        .trim()
        .to_owned()
}

fn text_of(buffer: &[u16]) -> String {
    let length = buffer
        .iter()
        .position(|unit| *unit == 0)
        .unwrap_or(buffer.len());
    String::from_utf16_lossy(&buffer[..length])
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::{ScreenIdentity, decode_edid};

    /// A base block as a Dell monitor writes it: maker 0x10AC ("DEL"),
    /// product 0xA0B4, serial 7716, a serial text and a name descriptor.
    fn sample() -> Vec<u8> {
        let mut edid = vec![0u8; 128];
        edid[..8].copy_from_slice(&[0x00, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0x00]);
        edid[8..10].copy_from_slice(&[0x10, 0xAC]);
        edid[10..12].copy_from_slice(&[0xB4, 0xA0]);
        edid[12..16].copy_from_slice(&7716u32.to_le_bytes());
        let mut descriptor = |start: usize, tag: u8, text: &[u8]| {
            edid[start + 3] = tag;
            edid[start + 5..start + 5 + text.len()].copy_from_slice(text);
        };
        descriptor(72, 0xFF, b"5KC7R83\n    ");
        descriptor(90, 0xFC, b"DELL U2720Q\n ");
        edid
    }

    #[test]
    fn a_dell_block_reads_its_maker_product_serials_and_name() {
        assert_eq!(
            decode_edid(&sample()),
            ScreenIdentity {
                device_path: None,
                manufacturer: Some("DEL".to_owned()),
                product: Some("A0B4".to_owned()),
                serial_number: Some(7716),
                serial_text: Some("5KC7R83".to_owned()),
                name: Some("DELL U2720Q".to_owned()),
            }
        );
    }

    #[test]
    fn a_zero_serial_and_a_broken_block_give_no_clue() {
        let mut edid = sample();
        edid[12..16].copy_from_slice(&[0, 0, 0, 0]);
        assert_eq!(decode_edid(&edid).serial_number, None);
        edid[0] = 0x01;
        assert_eq!(decode_edid(&edid), ScreenIdentity::default());
        assert_eq!(decode_edid(&sample()[..100]), ScreenIdentity::default());
    }

    #[test]
    fn only_a_display_descriptor_header_names_the_monitor() {
        let mut edid = sample();
        // A detailed timing block whose fourth byte happens to read as the
        // name's tag.
        edid[54..60].copy_from_slice(&[0x01, 0x1D, 0x00, 0xFC, 0x00, b'X']);
        assert_eq!(decode_edid(&edid).name.as_deref(), Some("DELL U2720Q"));
    }
}
