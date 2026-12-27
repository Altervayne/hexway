//! Where Hexway's source code is, for About's row that opens it, and where its
//! releases are looked for.

/// The page of the source code, an `https://` address; empty while there is
/// none, and then nothing mentions one.
const SOURCE_ADDRESS: &str = "https://github.com/Altervayne/hexway";

/// The page of the source code, when there is one.
pub fn source_address() -> Option<&'static str> {
    Some(SOURCE_ADDRESS).filter(|address| address.starts_with("https://"))
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::{SOURCE_ADDRESS, source_address};

    #[test]
    fn the_address_is_offered_whole_or_there_is_none() {
        assert_eq!(source_address().unwrap_or_default(), SOURCE_ADDRESS, "an address that is not https:// opens nothing");
    }
}
