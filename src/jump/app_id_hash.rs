//! The name Windows gives an app's jump list files: a CRC-64 of its
//! AppUserModelID in upper case as UTF-16 little-endian, reflected, over the
//! polynomial 0x92C64265D32139A4, starting from all bits set with nothing
//! flipped at the end, as 16 lower-case hex digits. A desktop app's implicit
//! ID is its program's path with the known folder as its GUID, so Notepad is
//! `{1AC14E77-02E7-4E5D-B744-2EB1AE5198B7}\notepad.exe`.

/// The CRC's reflected polynomial.
const POLYNOMIAL: u64 = 0x92C6_4265_D321_39A4;

/// The file name stem of the jump lists of the app `id`.
pub fn app_id_hash(id: &str) -> String {
    let mut crc = u64::MAX;
    let upper = id.chars().map(|character| {
        // A letter whose capital is several characters keeps its own case.
        let mut capitals = character.to_uppercase();
        match (capitals.next(), capitals.next()) {
            (Some(capital), None) => capital,
            _ => character,
        }
    });
    let mut units = [0u16; 2];
    for character in upper {
        for unit in character.encode_utf16(&mut units) {
            for byte in unit.to_le_bytes() {
                crc ^= u64::from(byte);
                for _ in 0..8 {
                    crc = if crc & 1 == 1 { (crc >> 1) ^ POLYNOMIAL } else { crc >> 1 };
                }
            }
        }
    }
    format!("{crc:016x}")
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::app_id_hash;

    #[test]
    fn the_published_app_ids_hash_to_their_published_file_names() {
        assert_eq!(app_id_hash("Microsoft.InternetExplorer.Default"), "28c8b86deab549a1");
        assert_eq!(app_id_hash("Microsoft.Windows.StickyNotes"), "337ed59af273c758");
        let system = r"{1AC14E77-02E7-4E5D-B744-2EB1AE5198B7}\notepad.exe";
        assert_eq!(app_id_hash(system), "9b9cdc69c1c24e2b", "64-bit Notepad");
        let system_x86 = r"{D65231B0-B2F1-4857-A4CE-A8E7C6EA7D27}\notepad.exe";
        assert_eq!(app_id_hash(system_x86), "918e0ecb43d17e23", "32-bit Notepad");
    }

    #[test]
    fn an_app_id_hashes_the_same_in_any_case() {
        assert_eq!(app_id_hash("microsoft.windows.stickynotes"), "337ed59af273c758");
        assert_eq!(app_id_hash("stra\u{df}e"), app_id_hash("STRA\u{df}E"), "a capital of two letters is left alone");
    }
}
