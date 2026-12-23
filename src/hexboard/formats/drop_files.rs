//! A `CF_HDROP` block, the `DROPFILES` list: a 20 byte header giving where the
//! names start and whether they are UTF-16, then each path with its NUL and
//! one more NUL. A list in the system code page is read only when it is
//! ASCII. Paths are UTF-16.

// -- Crate Imports --
use super::{FormatError, double_word};

const HEADER_BYTES: usize = 20;
/// The longest list read, far past what a folder of files needs.
const LONGEST_LIST: usize = 16 * 1024 * 1024;

/// The paths of the block `bytes`, in order.
pub fn parse(bytes: &[u8]) -> Result<Vec<Vec<u16>>, FormatError> {
    let start = double_word(bytes, 0)? as usize;
    let wide = double_word(bytes, 16)? != 0;
    if start < HEADER_BYTES {
        return Err(FormatError::Malformed);
    }
    let list = bytes.get(start..).ok_or(FormatError::Truncated)?;
    let width = if wide { 2 } else { 1 };
    let mut paths = Vec::new();
    let mut path = Vec::new();
    for (index, unit) in list.chunks_exact(width).enumerate() {
        if index >= LONGEST_LIST / width {
            return Err(FormatError::TooLarge);
        }
        let unit = match unit {
            [byte] if !byte.is_ascii() => return Err(FormatError::Unsupported),
            [byte] => u16::from(*byte),
            _ => u16::from_le_bytes([unit[0], unit[1]]),
        };
        if unit != 0 {
            path.push(unit);
        } else if path.is_empty() {
            return Ok(paths);
        } else {
            paths.push(std::mem::take(&mut path));
        }
    }
    Err(FormatError::Truncated)
}

/// The UTF-16 block of `paths`; `None` for a path that is empty or holds a
/// NUL, which would end the list early.
pub fn build(paths: &[Vec<u16>]) -> Option<Vec<u8>> {
    if paths.iter().any(|path| path.is_empty() || path.contains(&0)) {
        return None;
    }
    // The list's offset, the drop point (x, y), whether that point is in a
    // non-client area, and whether the names are wide.
    let mut bytes: Vec<u8> = [HEADER_BYTES as u32, 0, 0, 0, 1].into_iter().flat_map(u32::to_le_bytes).collect();
    for path in paths {
        bytes.extend(path.iter().chain(&[0]).flat_map(|unit| unit.to_le_bytes()));
    }
    // An empty list still ends with two NULs.
    let ending: &[u8] = if paths.is_empty() { &[0; 4] } else { &[0; 2] };
    bytes.extend_from_slice(ending);
    Some(bytes)
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::{FormatError, LONGEST_LIST, build, parse};

    fn wide(paths: &[&str]) -> Vec<Vec<u16>> {
        paths.iter().map(|path| path.encode_utf16().collect()).collect()
    }

    fn ansi(list: &[u8]) -> Vec<u8> {
        let mut bytes: Vec<u8> = [20u32, 0, 0, 0, 0].into_iter().flat_map(u32::to_le_bytes).collect();
        bytes.extend_from_slice(list);
        bytes
    }

    #[test]
    fn any_number_of_paths_reads_back_as_built() {
        let many: Vec<String> = (0..1000).map(|number| format!(r"C:\f\{number}.txt")).collect();
        let many: Vec<&str> = many.iter().map(String::as_str).collect();
        for paths in [wide(&[]), wide(&[r"C:\a b\c.txt"]), wide(&[r"\\server\share\x", "D:\\\u{e9}"]), wide(&many)] {
            assert_eq!(parse(&build(&paths).unwrap()), Ok(paths));
        }
    }

    #[test]
    fn a_path_that_would_break_the_list_is_not_built() {
        assert_eq!(build(&wide(&["a", ""])), None);
        assert_eq!(build(&wide(&["a\0b"])), None);
    }

    #[test]
    fn a_code_page_list_is_read_only_when_ascii() {
        assert_eq!(parse(&ansi(b"C:\\a\0b\0\0")), Ok(wide(&["C:\\a", "b"])));
        assert_eq!(parse(&ansi(b"C:\\\xE9\0\0")), Err(FormatError::Unsupported));
    }

    #[test]
    fn a_block_cut_at_any_byte_is_refused() {
        for bytes in [build(&wide(&["C:\\a", "C:\\bb"])).unwrap(), build(&[]).unwrap(), ansi(b"a\0b\0\0")] {
            let needed = if bytes.len() == 24 { 22 } else { bytes.len() };
            for length in 0..needed {
                assert!(parse(&bytes[..length]).is_err(), "{length} of {}", bytes.len());
            }
        }
    }

    #[test]
    fn a_damaged_byte_never_panics_and_a_wild_offset_is_refused() {
        let bytes = build(&wide(&["C:\\a"])).unwrap();
        for at in 0..bytes.len() {
            for value in [0, 1, 0x80, 0xFF] {
                let mut damaged = bytes.clone();
                damaged[at] = value;
                let _ = parse(&damaged);
            }
        }
        let offset = |value: u32| parse(&[value.to_le_bytes().to_vec(), bytes[4..].to_vec()].concat());
        assert_eq!(offset(u32::MAX), Err(FormatError::Truncated));
        assert_eq!(offset(4), Err(FormatError::Malformed));
        let mut endless = bytes[..20].to_vec();
        endless.resize(20 + LONGEST_LIST + 2, 1);
        assert_eq!(parse(&endless), Err(FormatError::TooLarge));
    }
}
