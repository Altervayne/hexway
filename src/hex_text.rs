//! The one writer of a colour as `#RRGGBB`, upper case: the form stored in
//! files, copied by Hexpick and answered by Start. Config and render each
//! have their own colour type and neither may import the other, so both
//! call this.

/// `#RRGGBB` for the three channels.
pub(crate) fn hex_text(red: u8, green: u8, blue: u8) -> String {
    format!("#{red:02X}{green:02X}{blue:02X}")
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::hex_text;

    #[test]
    fn channels_are_two_upper_case_digits_each() {
        assert_eq!(hex_text(242, 140, 40), "#F28C28");
        assert_eq!(hex_text(0, 5, 255), "#0005FF");
    }

    #[test]
    fn both_colour_types_write_what_this_writes() {
        use crate::config::HexColour;
        use crate::render::theme::Rgb8;
        let (red, green, blue) = (18, 200, 99);
        assert_eq!(HexColour { red, green, blue }.canonical_text(), hex_text(red, green, blue));
        assert_eq!(Rgb8::new(red, green, blue).hex_text(), hex_text(red, green, blue));
    }
}
